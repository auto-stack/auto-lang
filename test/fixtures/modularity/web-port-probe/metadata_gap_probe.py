"""Compile A, park its owner, compile/activate B, then activate A on one thread."""
import argparse
import http.client
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import uuid


def get(port, path):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    try:
        conn.request("GET", path)
        response = conn.getresponse()
        body = response.read()
        try:
            value = json.loads(body)
        except ValueError:
            value = body.decode(errors="replace")
        return response.status, value
    finally:
        conn.close()


def ready(child, port, path, expected):
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        assert child.poll() is None, "owner exited before ready"
        try:
            actual = get(port, path)
            assert actual == (200, expected), ("program metadata crossed the compile/main/activation gap", actual)
            return
        except (OSError, http.client.HTTPException):
            time.sleep(0.03)
    raise AssertionError("own exact response never became ready")


def write_gap_services(first, second, base, prefix, ordinary):
    """The owner task parks *after* compiling A, before activating its routes."""
    from av_source import service_helpers

    # The AV file channel passes the original path to main. Both programs
    # declare same_name and later with distinct paths and parameter/return types.
    dispatch = r'''
fn main() int {
    let region = mem_alloc(4096)
    let n = read_request_into(region)
    var i = 5
    var path Str = ""
    for i < n && mem_read_u8(region, i) != 32 {
        path = path + char.from_codepoint(mem_read_u8(region, i)).to(Str)
        i = i + 1
    }
    let freed = mem_free(region)
    var status Str = "200 OK"
    var body Str = ""
'''
    finish = r'''
    let count = write_response_text(status, body)
    if count <= 0 { return 1 }
    return 0
}
'''
    if ordinary:
        first.write_text("fn main() void { print(40 + 2) }", encoding="utf-8")
    else:
        first.write_text(
            '#[api(method = "GET", path = "/one/:n")]\n'
            f'fn same_name(n int) int {{ return n + {base} }}\n'
            '#[api(method = "GET", path = "/later")]\n'
            'fn later() int { return 25 }\n' + service_helpers() + dispatch + r'''
    if path == "later" {
        body = int_to_str(later())
    } else {
        var j = 4
        var value = 0
        for j < path.len() {
            let c = path.char_at(j).to_codepoint()
            if c < 48 || c > 57 { break }
            value = value * 10 + c - 48
            j = j + 1
        }
        if j == 4 || j != path.len() {
            status = "400 Bad Request"
            body = "{}"
        } else {
            body = int_to_str(same_name(value))
        }
    }
''' + finish, encoding="utf-8")
    second.write_text(
        '#[api(method = "GET", path = "/two/:word")]\n'
        f'fn same_name(word Str) Str {{ return "{prefix}" + word }}\n'
        '#[api(method = "GET", path = "/other")]\n'
        'fn later() int { return 240 }\n' + service_helpers() + dispatch + r'''
    if path == "other" {
        body = int_to_str(later())
    } else {
        var word Str = ""
        var j = 4
        for j < path.len() {
            word = word + path.char_at(j).to(Str)
            j = j + 1
        }
        body = "\"" + same_name(word) + "\""
    }
''' + finish, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", type=Path, required=True)
    parser.add_argument("--ordinary-first", action="store_true")
    args = parser.parse_args()
    nonce = uuid.uuid4().hex
    base = int(nonce[:7], 16) + 1000
    prefix = "second-" + nonce + "-"
    scratch = Path(tempfile.gettempdir()) / "metadata-gap-runs"
    scratch.mkdir(parents=True, exist_ok=True)
    with socket.socket() as a, socket.socket() as b:
        a.bind(("127.0.0.1", 0))
        b.bind(("127.0.0.1", 0))
        ports = a.getsockname()[1], b.getsockname()[1]
    with tempfile.TemporaryDirectory(dir=scratch) as temporary:
        root = Path(temporary)
        first, second = root / "a.at", root / "b.at"
        write_gap_services(first, second, base, prefix, args.ordinary_first)
        with (root / "stdout").open("w+") as stdout, (root / "stderr").open("w+") as stderr:
            child = subprocess.Popen([str(args.exe.resolve()), str(first), str(second), *map(str, ports)], stdin=subprocess.PIPE, stdout=stdout, stderr=stderr, text=True,
                                     env=dict(os.environ, PLAN890_METADATA_GAP="1", PLAN890_ORDINARY_FIRST="1" if args.ordinary_first else "0", AUTO_EXECUTION_ENGINE="av"))
            try:
                ready(child, ports[1], "/two/hello", prefix + "hello")
                if args.ordinary_first:
                    deadline = time.monotonic() + 5
                    while "gap first result=42" not in (root / "stdout").read_text():
                        assert child.poll() is None and time.monotonic() < deadline, "ordinary owner inherited another program's routes or required its adapter"
                        time.sleep(0.03)
                    with socket.socket() as unused:
                        unused.bind(("127.0.0.1", ports[0]))
                else:
                    ready(child, ports[0], "/one/7", base + 7)
                    assert get(ports[0], "/later") == (200, 25)
                assert get(ports[1], "/other") == (200, 240)
                if not args.ordinary_first:
                    assert get(ports[0], "/one/not-int")[0] == 400
                assert get(ports[1], "/two/7") == (200, prefix + "7")
            finally:
                if child.poll() is None:
                    child.stdin.write("shutdown\n")
                    child.stdin.flush()
                    try:
                        child.wait(timeout=20)
                    except subprocess.TimeoutExpired:
                        child.kill()
                        child.wait(timeout=5)
                        raise
                stdout.seek(0)
                stderr.seek(0)
                print(stdout.read(), end="")
                diagnostics = stderr.read()
                print(diagnostics, end="")
            assert child.returncode == 0 and "two owners drained" in (root / "stdout").read_text()
            assert diagnostics.count("isolation runtime=external") == (1 if args.ordinary_first else 2)
            print(json.dumps({"scope": "compile-main-activation-gap", "actual_owner_parked": True, "ordinary_first": args.ordinary_first, "own_routes_params_returns": True, "both_drained": True}))


if __name__ == "__main__":
    main()
