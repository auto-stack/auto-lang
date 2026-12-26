"""Source-bound exact controls for a small number of explicit call sites.
GDB owns its own child. No process is attached by PID or modified on disk.
"""
import re

from cycle import read, require


def symbol_table(exe):
    listing = read("nm", "--defined-only", "--print-size", "-n", exe)
    symbols = {}
    for line in listing.splitlines():
        fields = line.split()
        if len(fields) == 4 and fields[2] in ("t", "T"):
            addr, length, _, name = fields
            symbols.setdefault(name, []).append((int(addr, 16), int(length, 16)))
    return symbols


def unique(symbols, name):
    entries = symbols.get(name, ())
    require(len(entries) == 1 and entries[0][1] > 0, f"missing or ambiguous function {name}")
    return entries[0]


def call_sites(exe, address, size, target):
    """Check CLIF's literal LDR -> B over address -> BLR, not just data hits."""
    body = read("objdump", "-d", f"--start-address={address}", f"--stop-address={address + size}", exe)
    words = {int(pc, 16): int(word, 16) for pc, word in
             re.findall(r"^\s*([0-9a-f]+):\s+([0-9a-f]{8})\s+", body, re.M)}
    require(len(words) * 4 == size, "incomplete function")
    sites = []
    for pc, word in words.items():
        if word & ~31 == 0x58000040 and words.get(pc + 4) == 0x14000003:
            if (words.get(pc + 8), words.get(pc + 12)) != (target & 0xffffffff, target >> 32):
                continue
            # An unfamiliar layout is not evidence of a removed operation.
            require(words.get(pc + 16) == 0xd63f0000 | ((word & 31) << 5),
                    "unresolved indirect call")
            sites.append(pc + 16)
    return sites


def count(sample, exe, env, addresses, name, expected=0):
    script = sample.dir / f"{name}.gdb"
    lines = [
        "set pagination off", "set confirm off", "set disable-randomization off",
        "set auto-load off", "set startup-with-shell off", "starti", "python print('probe-pid', gdb.selected_inferior().pid)",
    ]
    for i, addr in enumerate(addresses):
        lines.extend([
            f"set $n{i} = 0",
            f"break *0x{addr:x}", "commands", "silent", f"set $n{i} = $n{i} + 1",
            "continue", "end",
        ])
    lines += ["continue", 'printf "probe-exit %d\\n", $_exitcode']
    for i, addr in enumerate(addresses):
        lines.append(f'printf "probe-hit {addr} %d\\n", $n{i}')
    script.write_text("\n".join(lines) + "\n")
    out = sample.call(name, ["gdb", "-nx", "-q", "-batch", "-iex", "set debuginfod enabled off",
                             "-iex", "set auto-load off", "-x", script, "--args", exe], env).decode()
    hits = {int(pc): int(n) for pc, n in re.findall(r"^probe-hit (\d+) (\d+)$", out, re.M)}
    pids = re.findall(r"^probe-pid (\d+)$", out, re.M)
    require(len(pids) == 1 and hits.keys() == set(addresses)
            and re.findall(r"^probe-exit (.*)$", out, re.M) == [str(expected)], f"incomplete count: {name}")
    return int(pids[0]), hits
