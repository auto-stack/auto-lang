"""Windows integration gate for both retained PLAN-768 C ABI snapshots.

Use a locked AutoTerm source tree and the MSVC libloading rlib from AutoLang.
This exercises the original Rust blocks. It never regenerates or edits them.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time

PILOT = Path(__file__).resolve().parents[1] / "crates/auto-lang/test/cases/pilot"
GOLDENS = {
    "static": "b2481e447e4554f90514f1183f41ca5b39213ae35b30037d10c20e65b3da9a0a",
    "dynamic": "62d78ef17f28c54bbca198d5b7cade8b89d6fe4925077488bb924b6781e04fd7",
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sources():
    document = (PILOT / "a2r-cabi.document.case.ad").read_text(encoding="utf-8")
    parts = re.split(r"(?m)^## Case: ", document)[1:]
    require(len(parts) == 2, "expected two C ABI faces")
    seen = set()
    for part in parts:
        face = re.search(r'(?m)^id: "trans\.cabi\.(static|dynamic)"$', part)[1]
        require(face not in seen, "duplicate C ABI face")
        seen.add(face)
        manifest = json.loads(re.search(r"(?ms)^#### \S+\.json\n\n~~~~auto\n(.*?)^~~~~", part)[1])
        rust = re.search(r"(?ms)^#### use_c_" + face + r"\.rs\n\n~~~~rust\n(.*?)^~~~~", part)[1]
        require(manifest["link"] == face and manifest["library"] == "autoterm_core"
                and manifest["abi"] == "c", "wrong ABI identity")
        names = [f["name"] for f in manifest["functions"]]
        require(len(names) == len(set(names)) == 12 and
                all("pub fn " + n + "(" in rust for n in names), "incomplete engine face")
        require(hashlib.sha256(rust.encode()).hexdigest() == GOLDENS[face], "snapshot drift")
        yield face, rust


def run_engine(exe, dll):
    # A suspended launch keeps the entire PTY tree in the job before main.
    import win32api
    import win32con
    import win32event
    import win32file
    import win32job
    import win32process
    import win32security

    env = dict(os.environ, AUTO_FFI_TRACE="1")
    env.pop("AUTOTERM_CORE_DLL", None)
    if dll:
        env["AUTOTERM_CORE_DLL"] = str(dll)
    job = win32job.CreateJobObject(None, "pilot-" + str(os.getpid()) + exe.stem)
    limits = win32job.QueryInformationJobObject(job, win32job.JobObjectExtendedLimitInformation)
    limits["BasicLimitInformation"]["LimitFlags"] |= win32job.JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
    win32job.SetInformationJobObject(job, win32job.JobObjectExtendedLimitInformation, limits)
    sa = win32security.SECURITY_ATTRIBUTES()
    sa.bInheritHandle = 1
    info = win32process.STARTUPINFO()
    info.dwFlags |= win32con.STARTF_USESTDHANDLES
    info.hStdInput = win32file.CreateFile("NUL", win32con.GENERIC_READ, 3, sa,
                                        win32con.OPEN_EXISTING, 0, None)
    outputs = [exe.with_suffix(ext) for ext in (".stdout", ".stderr")]
    info.hStdOutput, info.hStdError = [
        win32file.CreateFile(str(path), win32con.GENERIC_WRITE, 3, sa, win32con.CREATE_NEW, 0, None)
        for path in outputs]
    flags = win32con.CREATE_SUSPENDED | subprocess.CREATE_NO_WINDOW | 0x400
    proc, thread, _, _ = win32process.CreateProcess(
        str(exe), subprocess.list2cmdline([str(exe)]), None, None, True,
        flags, env, str(exe.parent), info)
    try:
        try:
            win32job.AssignProcessToJobObject(job, proc)
        except Exception:
            win32api.TerminateProcess(proc, 1)
            raise
        win32process.ResumeThread(thread)
        require(win32event.WaitForSingleObject(proc, 7000) == 0, "engine timeout")
        code = win32process.GetExitCodeProcess(proc)
        for _ in range(40):
            counts = win32job.QueryInformationJobObject(job, win32job.JobObjectBasicAccountingInformation)
            if counts["ActiveProcesses"] == 0:
                break
            time.sleep(.05)
        require(counts["ActiveProcesses"] == 0 and counts["TotalProcesses"] >= 2,
                "missing PTY child or surviving process")
    finally:
        for handle in (job, thread, proc, info.hStdInput, info.hStdOutput, info.hStdError):
            handle.Close()
    trace = outputs[1].read_text(encoding="utf-8")
    require(code == 0 and outputs[0].read_bytes() == b"false\n", "invalid terminal handle")
    events = re.findall(r"\[(DLL_\w+)\].*?op=(\w+) ptr=(0x[0-9a-f]+)", trace)
    require([(phase, op) for phase, op, _ in events] == [
        ("DLL_ENTER", "spawn"), ("DLL_EXIT", "spawn"),
        ("DLL_ENTER", "free"), ("DLL_EXIT", "free")], "wrong terminal lifecycle")
    require(events[2][2] == events[3][2] and int(events[2][2], 16), "invalid free")
    return dict(exit=code, processes=counts["TotalProcesses"], survivors=0, trace=trace)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("term", "libloading", "out"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    term, lib, out = (path.resolve() for path in (args.term, args.libloading, args.out))
    require(os.name == "nt" and lib.is_file() and (term / "Cargo.lock").is_file(),
            "Windows MSVC, pywin32, locked AutoTerm and libloading rlib required")
    cases = list(sources())
    out.mkdir(parents=True, exist_ok=False)
    target = out / "target"
    core = target / "debug"
    build = ["--locked", "--offline", "-p", "autoterm-core", "--lib", "--target-dir", str(target)]
    subprocess.run(["cargo", "build", *build], cwd=term, check=True)
    native = subprocess.run(["cargo", "rustc", *build, "--crate-type=staticlib",
                             "--", "--print=native-static-libs"], cwd=term,
                            stderr=subprocess.PIPE, check=True).stderr.decode()
    (out / "static-build.log").write_text(native, encoding="utf-8")
    flags = re.search(r"native-static-libs: (.+)", native)[1].split()
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
         "--filter-platform", "x86_64-pc-windows-msvc"], cwd=term))
    dirs = [Path(p["manifest_path"]).parent / "lib" for p in metadata["packages"]
            if p["name"] == "windows_x86_64_msvc"]
    report = {"lock": digest(term / "Cargo.lock"), "libloading": digest(lib), "cases": {}}
    for face, rust in cases:
        source = out / (face + ".rs")
        source.write_bytes(rust.encode())
        exe = source.with_suffix(".exe")
        command = ["rustc", "--edition=2021", str(source), "-o", str(exe)]
        if face == "static":
            engine = core / "autoterm_core.lib"
            command += ["-l", "static=autoterm_core", "-L", "native=" + str(core)]
            for directory in dirs:
                command += ["-L", "native=" + str(directory)]
            command.extend("-Clink-arg=" + flag for flag in flags)
        else:
            engine = core / "autoterm_core.dll"
            command += ["--extern", "libloading=" + str(lib), "-L", "dependency=" + str(lib.parent)]
        subprocess.run(command, cwd=out, check=True)
        start = time.monotonic()
        result = run_engine(exe, engine if face == "dynamic" else None)
        result.update(golden=digest(source), engine=digest(engine), exe=digest(exe),
                      seconds=time.monotonic() - start)
        report["cases"]["trans.cabi." + face] = result
    (out / "receipt.json").write_text(json.dumps(report, indent=2), encoding="utf-8")


if __name__ == "__main__":
    main()
