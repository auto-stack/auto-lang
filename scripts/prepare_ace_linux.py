#!/usr/bin/env python3
"""Cross-build the ACE Linux debug/test bundle from a clean Windows checkout."""

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

from ace_linux_suite import CONFIG, REPL_BINARY, SCHEMA, TARGET, check_elf, load_group, sha256

ROOT = Path(__file__).resolve().parents[1]
ACE = ROOT / 'experimental' / 'ace'
NATIVE = ACE / 'crates' / 'native'
ZIG_TARGET = 'x86_64-linux-musl'


class Preparation:
    def __init__(self, work):
        self.work = work
        self.commands = []

    def run(self, argv, *, env=None, payload=None):
        argv = [str(item) for item in argv]
        started = time.monotonic()
        process = subprocess.run(argv, cwd=ACE, env=env, input=payload, text=True,
                                 encoding='utf-8', errors='replace', capture_output=True,
                                 timeout=900)
        number = len(self.commands)
        (self.work / f'{number:02}.stdout').write_text(process.stdout, encoding='utf-8')
        (self.work / f'{number:02}.stderr').write_text(process.stderr, encoding='utf-8')
        self.commands.append({'argv': argv, 'exit': process.returncode,
                              'wall_seconds': time.monotonic() - started})
        return process

    def checked(self, argv, **kwargs):
        process = self.run(argv, **kwargs)
        if process.returncode:
            raise ValueError(f'preparation command failed with exit {process.returncode}; '
                             f'see {self.work / f"{len(self.commands)-1:02}.stderr"}')
        return process.stdout.strip()

    def cargo(self, args, target_name, *, env=None):
        output = self.checked(['cargo', *args, '--locked', '--target-dir', ACE / 'target', '--message-format=json'], env=env)
        document = [json.loads(line) for line in output.splitlines()]
        paths = [Path(row['executable']) for row in document
                 if row.get('reason') == 'compiler-artifact' and row.get('executable')
                 and row['target']['name'] == target_name]
        if len(paths) != 1:
            raise ValueError(f'expected one Cargo artifact for {target_name}: {paths}')
        return paths[0]


def expected_tests():
    cases = NATIVE / 'tests' / 'cases'
    names = []
    namespaces = re.findall(r'^mod (\w+);$', (cases / 'linux.rs').read_text(encoding='utf-8'), re.M)
    for namespace in namespaces:
        rust = (cases / f'{namespace}.rs').read_text(encoding='utf-8')
        tests = re.findall(r'^#\[test\]\r?\nfn (\w+)\(', rust, re.M)
        if not tests:
            raise ValueError(f'Linux test module has no frozen function identities: {namespace}')
        names.extend(f'linux::{namespace}::{name}' for name in tests)
    if not names:
        raise ValueError('Linux test set is empty')
    return sorted(names)


def cross_env(zig, work):
    if '%' in str(zig) or any(char in str(zig) for char in '\r\n"'):
        raise ValueError('Zig path cannot be represented in a Windows command file')
    cc = work / 'zig-cc.cmd'
    ar = work / 'zig-ar.cmd'
    cc.write_text(f'@"{zig}" cc -target {ZIG_TARGET} %*\n', encoding='ascii')
    ar.write_text(f'@"{zig}" ar %*\n', encoding='ascii')
    env = {**os.environ, 'RUSTC_WRAPPER': '', 'RUSTC_WORKSPACE_WRAPPER': '',
           'CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER': str(cc),
           'CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS':
               '-C linker-flavor=gcc -C link-self-contained=no',
           'CC_x86_64_unknown_linux_musl': str(cc), 'CFLAGS_x86_64_unknown_linux_musl': '-fPIC',
           'AR_x86_64_unknown_linux_musl': str(ar), 'CRATE_CC_NO_DEFAULTS': '1',
           'ZIG_GLOBAL_CACHE_DIR': str(work / 'zig-cache'),
           'ZIG_LOCAL_CACHE_DIR': str(work / 'zig-local')}
    for name in ('RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS'):
        env.pop(name, None)
    return cc, env


def generate(route, worker, source, bundle, prep, zig, cc, env):
    out = prep.work / route
    request = {'op': 'daily-emit' if route == 'a2r' else 'daily-emit-c', 'profile': 'language',
               'entry': 'main', 'caps': ['ac.source.language.av/v1', 'console.stdout'],
               'source_path': str(source), 'out_dir': str(out)}
    process = prep.run([worker], payload=json.dumps(request))
    receipt = json.loads(process.stdout)
    if process.returncode or receipt.get('status') != 'ok':
        return {'status': 'blocked', 'stage': 'emit',
                'diagnostic': receipt.get('detail', process.stderr)}
    if receipt['source_sha256'] != sha256(source):
        raise ValueError(f'{route} source identity changed across generation')
    product = bundle / f'hello-{route}.elf'
    if route == 'a2r':
        command = ['rustc', '--edition', '2021', '--target', TARGET, '-C', f'linker={cc}',
                   '-C', 'linker-flavor=gcc', '-C', 'link-self-contained=no',
                   '-o', product, out / 'main.rs']
    else:
        command = [zig, 'cc', '-target', ZIG_TARGET, '-std=c11', '-o', product,
                   *sorted(out.glob('*.c'))]
    process = prep.run(command, env=env)
    if process.returncode:
        return {'status': 'blocked', 'stage': 'link', 'diagnostic': process.stderr[-2000:]}
    check_elf(product)
    return {'status': 'ready', 'fileset_sha256': sha256(out / 'manifest.json')}


def prepare(output, zig, elf_linker):
    if os.name != 'nt':
        raise ValueError('prepare the cross-build on native Windows')
    if not output.is_absolute() or output.resolve().is_relative_to(ROOT):
        raise ValueError('bundle output must be an absolute path outside the checkout')
    output = output.resolve()
    if not output.parent.is_dir():
        raise ValueError('bundle parent must be an existing plan material scope')
    if subprocess.check_output(['git', 'status', '--porcelain'], cwd=ROOT).strip():
        raise ValueError('bundle preparation needs a clean, frozen source checkout')
    check_elf(elf_linker, static=False)
    config = ROOT / 'scripts' / CONFIG
    group = load_group(config)
    output.mkdir()
    work = output.parent / (output.name + '-preparation')
    work.mkdir()
    prep = Preparation(work)
    cc, env = cross_env(zig, work)
    try:
        revision = prep.checked(['git', 'rev-parse', 'HEAD'])
        source = NATIVE / 'tests' / 'cases' / 'linux_hello.at'
        shutil.copyfile(source, output / 'hello.at')
        shutil.copyfile(ROOT / 'scripts' / 'ace_linux_suite.py', output / 'ace_linux_suite.py')
        shutil.copyfile(config, output / CONFIG)
        shutil.copyfile(elf_linker, output / 'elf-linker')
        sysroot = Path(prep.checked(['rustc', '--print', 'sysroot']))
        win_lld = sysroot / 'lib' / 'rustlib' / 'x86_64-pc-windows-msvc' / 'bin' / 'rust-lld.exe'
        versions = {'rustc': prep.checked(['rustc', '-Vv']), 'cargo': prep.checked(['cargo', '-V']),
                    'zig': prep.checked([zig, 'version']), 'zig_sha256': sha256(zig),
                    'win_rust_lld_sha256': sha256(win_lld)}
        text_object = output / 'linux-text.o'
        prep.checked(['rustc', '--edition', '2021', '--crate-type', 'lib', '--emit', 'obj',
                      '--target', TARGET, '-C', 'opt-level=2', '-C', 'debug-assertions=off',
                      '-C', 'overflow-checks=off', '-C', 'panic=abort', '-o', text_object,
                      NATIVE / 'src' / 'linux_text_runtime.rs'])
        host = prep.cargo(['build', '-p', 'ace-native', '--example', 'ace-linux-hello'],
                          'ace-linux-hello')
        prep.checked([host, source, output],
                     env={**os.environ, 'AC741_RUST_LLD': str(win_lld),
                          'ACE_LINUX_TEXT_OBJECT': str(text_object)})
        av = prep.cargo(['build', '--target', TARGET, '-p', 'ace-av-core', '--bin',
                         'mn-linux-av-runner'], 'mn-linux-av-runner', env=env)
        shutil.copyfile(av, output / 'mn-linux-av-runner')
        repl = prep.cargo(['build', '--target', TARGET, '-p', 'ace-session-host', '--bin', REPL_BINARY],
                          REPL_BINARY, env=env)
        shutil.copyfile(repl, output / REPL_BINARY)
        worker = prep.cargo(['build', '-p', 'ace-a2x-worker', '--bin', 'a2x-worker'], 'a2x-worker')
        generated = {'av': {'status': 'ready'}, 'ac': {'status': 'ready'}}
        for route in ('a2r', 'a2c'):
            generated[route] = generate(route, worker, source, output, prep, zig, cc, env)
        tests = prep.cargo(['test', '--target', TARGET, '--no-run', *group['args']],
                           'linux', env=env)
        shutil.copyfile(tests, output / 'ace-native-linux')
        for path in output.glob('*.elf'):
            check_elf(path)
        for name in ('ace-native-linux', 'mn-linux-av-runner', REPL_BINARY):
            check_elf(output / name)
        check_elf(text_object, relocatable=True)
        if (prep.checked(['git', 'rev-parse', 'HEAD']) != revision
                or prep.checked(['git', 'status', '--porcelain'])):
            raise ValueError('source changed during bundle preparation')
        manifest = {'schema': SCHEMA, 'revision': revision, 'target': TARGET,
                    'profile': 'debug/test', 'lock_sha256': sha256(ACE / 'Cargo.lock'),
                    'tools': versions, 'generated': generated, 'tests': expected_tests(),
                    'commands': prep.commands,
                    'files': {path.name: sha256(path) for path in sorted(output.iterdir())}}
        receipt = output / 'manifest.json'
        receipt.write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
        print(f'bundle {output}\nrevision {revision}\nmanifest SHA-256 {sha256(receipt)}')
    finally:
        (work / 'commands.json').write_text(json.dumps(prep.commands, indent=2) + '\n', encoding='utf-8')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--zig', required=True, type=Path)
    parser.add_argument('--elf-linker', required=True, type=Path, help='native Linux ELF linker staged for the VM')
    args = parser.parse_args()
    try:
        prepare(args.out, args.zig.resolve(strict=True), args.elf_linker.resolve(strict=True))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(2, f'ace-linux prepare: {error}\n')


if __name__ == '__main__':
    raise SystemExit(main())
