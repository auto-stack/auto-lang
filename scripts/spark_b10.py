#!/usr/bin/env python3
"""PLAN-1378 console comparison, local ARM extension. Prepare before measuring."""
import argparse
import json
import os
from pathlib import Path
import platform
import selectors
import shutil
import subprocess
import sys
from time import monotonic_ns

from ace_linux_suite import EXPECTED_HELLO, sha256
from spark_parity import BIN, EXAMPLES, ROOT, TARGET, check_elf, command, rustc, write

SOURCE = ROOT / 'crates/native/tests/cases/linux_hello.at'
RUNNER = ROOT / 'target' / TARGET / 'debug/mn-linux-av-runner'
ROUTES = ['av', 'ac', 'a2r']
FILES = ['hello.at', 'hello.abc', 'av-owner.txt', RUNNER.name, 'hello-ac.elf', 'hello-a2r.elf']


def identity(root):
    files = {}
    for name in FILES:
        file = root / name
        if file.is_symlink() or not file.is_file():
            raise ValueError(f'invalid input {name}')
        if name.endswith('.elf') or name == RUNNER.name:
            check_elf(file, static=True)
        files[name] = [sha256(file), file.stat().st_size]
    if sha256(SOURCE) != files['hello.at'][0]:
        raise ValueError('wrong Hello source')
    return dict(target=TARGET, host=platform.node(), lock=sha256(ROOT / 'Cargo.lock'),
                revision=subprocess.check_output(['git', 'rev-parse', 'HEAD']).decode().strip(),
                files=files)


def prepare(root):
    start = monotonic_ns()
    root.mkdir(parents=True)
    for tool in (EXAMPLES / 'ace-linux-hello', BIN / 'a2x-worker', RUNNER):
        check_elf(tool)
    src = root / 'hello.at'
    shutil.copyfile(SOURCE, src)
    shutil.copy2(RUNNER, root / RUNNER.name)
    build = root / 'build'
    build.mkdir()
    command([EXAMPLES / 'ace-linux-hello', src, build, '--aarch64'], build)
    for name in ('hello.abc', 'av-owner.txt', 'hello-ac.elf'):
        (build / name).rename(root / name)
    req = dict(op='daily-emit', profile='language', entry='main',
               caps=['ac.source.language.av/v1', 'console.stdout'],
               source_path=str(src), out_dir=str(build / 'emit'))
    reply = json.loads(command([BIN / 'a2x-worker'], build, req)[1])
    if reply['status'] != 'ok' or reply['source_sha256'] != sha256(src):
        raise ValueError('A2R source mismatch')
    rustc(build / 'emit/main.rs', root / 'hello-a2r.elf', build, ['-C', 'target-feature=+crt-static'])
    write(root / 'manifest.json', identity(root))
    print(sha256(root / 'manifest.json'), 'preparation_ns', monotonic_ns() - start)


def sample(root, route, out, label, memory):
    summary = out / f'{label}.json'
    argv = ([root / RUNNER.name, root / 'hello.abc', (root / 'av-owner.txt').read_text(),
             'd_main', 'console.stdout', summary] if route == 'av' else [root / f'hello-{route}.elf'])
    rss = out / f'{label}.rss'
    if memory:
        argv = ['/usr/bin/time', '-f', '%M', '-o', rss, *argv]
    with selectors.DefaultSelector() as events:
        start = monotonic_ns()
        with subprocess.Popen(argv, cwd=out, stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            try:
                events.register(child.stdout, selectors.EVENT_READ)
                if not events.select(10):
                    raise ValueError('no output in 10 seconds')
                first = os.read(child.stdout.fileno(), 1)
                seen = monotonic_ns()
                rest, err = child.communicate(timeout=10)
                end = monotonic_ns()
            except BaseException:
                child.kill()
                child.communicate()
                raise
    if child.returncode or err or first + rest != EXPECTED_HELLO:
        raise ValueError(f'{label}: {child.returncode} {first + rest!r} {err!r}')
    if route == 'av':
        guest = json.loads(summary.read_bytes())
        if guest.get('outcome') != 'success' or guest.get('entry_value') != 0:
            raise ValueError(f'wrong guest: {guest}')
    return (dict(rss_kib=int(rss.read_text())) if memory else
            dict(first_ns=seen - start, e2e_ns=end - start))


def measure(root, manifest_sha, out):
    file = root / 'manifest.json'
    if sha256(file) != manifest_sha or json.loads(file.read_bytes()) != identity(root):
        raise ValueError('wrong manifest, host, revision or artifact')
    out.mkdir()
    for route in ROUTES:
        sample(root, route, out, 'control', False)
    with (out / 'samples.jsonl').open('x') as results:
        for phase in ('time', 'rss'):
            for iteration, offset in enumerate([0, 0, 1, 2, 0, 1]):
                for route in ROUTES[offset:] + ROUTES[:offset]:
                    item = sample(root, route, out, f'{phase}-{iteration}', phase == 'rss')
                    print(json.dumps(dict(iteration=iteration, route=route, **item)), file=results, flush=True)
    if json.loads(file.read_bytes()) != identity(root) or sha256(file) != manifest_sha:
        raise ValueError('changed inputs during measurement')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    parser.add_argument('--manifest-sha256')
    parser.add_argument('--out', type=Path)
    args = parser.parse_args()
    if platform.system() != 'Linux' or platform.machine() != 'aarch64' or Path.cwd() != ROOT:
        parser.error('requires Spark ARM64 checkout root')
    if bool(args.manifest_sha256) != bool(args.out):
        parser.error('supply --out and --manifest-sha256 together')
    for path in [args.root, args.out]:
        if path and (not path.is_absolute() or path.resolve().is_relative_to(ROOT)):
            parser.error('use absolute paths outside the checkout')
    try:
        if args.out:
            measure(args.root, args.manifest_sha256, args.out)
        else:
            prepare(args.root)
    except (OSError, ValueError) as e:
        print(str(e), file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())
