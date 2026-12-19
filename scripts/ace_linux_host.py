"""Host-only tools for the language bundle. X1 proves tool identity, not the ABI."""

import os
from pathlib import Path
import platform
import shlex
import struct
import subprocess

import aunix_cross as x1
from ace_linux_suite import TARGET, check_elf, sha256

SPARK = 'aarch64-unknown-linux-gnu'
WINDOWS = 'x86_64-pc-windows-msvc'
GNU = 'x86_64-unknown-linux-gnu'
ZIG_TARGETS = {TARGET: 'x86_64-linux-musl', GNU: 'x86_64-linux-gnu.2.38'}


def command(*args):
    return subprocess.check_output(args, encoding='utf-8', timeout=30).strip()


def host_id():
    system = (platform.system(), platform.machine().lower())
    expected = {('Windows', 'amd64'): WINDOWS, ('Windows', 'x86_64'): WINDOWS,
                ('Linux', 'aarch64'): SPARK}.get(system)
    if not expected:
        raise ValueError(f'unsupported bundle preparation host: {system}')
    vv = command('rustc', '-Vv')
    if f'host: {expected}' not in vv.splitlines():
        raise ValueError(f'rustc host mismatch: expected {expected}')
    return expected


def check_environment(environ):
    # A global target or wrapper may also redirect the build scripts and proc macros.
    blocked = {'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_BUILD_TARGET',
               'CARGO_BUILD_RUSTFLAGS', 'CARGO_BUILD_RUSTC', 'RUSTC',
               'ACE_LINUX_ELF_LINKER', 'AC741_RUST_LLD', 'PYO3_CONFIG_FILE',
               'PYO3_CROSS', 'PYO3_CROSS_LIB_DIR', 'CC', 'AR', 'CFLAGS', 'LDFLAGS',
               'TARGET_CC', 'TARGET_AR', 'TARGET_CFLAGS', 'CARGO_BUILD_TARGET_DIR'}
    for target in ZIG_TARGETS:
        key = target.replace('-', '_')
        blocked.update('CARGO_TARGET_' + key.upper() + '_' + k
                       for k in ('LINKER', 'RUNNER', 'RUSTFLAGS'))
        blocked.update(f'{k}_{s}' for k in ('CC', 'AR', 'CFLAGS') for s in (key, target))
    bad = sorted(k for k in blocked if environ.get(k))
    if bad:
        raise ValueError('conflicting cross-build environment: ' + ', '.join(bad))


def require_std(target):
    root = Path(command('rustc', '--print', 'target-libdir', '--target', target))
    for crate in ('core', 'std'):
        if not any(root.glob(f'lib{crate}-*.rlib')):
            raise ValueError(f'missing Rust {target} {crate} in {root}')
    return root


def check_linker(path):
    """Inspect the guest executable without invoking it on either build host."""
    check_elf(path, static=False)
    with path.open('rb') as f:
        hdr = f.read(64)
        start, = struct.unpack_from('<Q', hdr, 32)
        step, count = struct.unpack_from('<HH', hdr, 54)
        if not start or not count or step < 56 or start + count * step > path.stat().st_size:
            raise ValueError('invalid guest linker program headers')
        interp = None
        for n in range(count):
            f.seek(start + n * step)
            ph = f.read(56)
            if struct.unpack_from('<I', ph)[0] == 3:
                offset, = struct.unpack_from('<Q', ph, 8)
                size, = struct.unpack_from('<Q', ph, 32)
                if interp or size > 4096 or offset + size > path.stat().st_size:
                    raise ValueError('invalid guest linker interpreter')
                f.seek(offset)
                raw = f.read(size)
                if not raw.startswith(b'/') or not raw.endswith(b'/ld-linux-x86-64.so.2\0'):
                    raise ValueError('wrong guest linker interpreter')
                interp = raw[:-1].decode('utf-8')
        if not struct.unpack_from('<Q', hdr, 24)[0]:
            raise ValueError('guest linker has no ELF entry point')
    return {'sha256': sha256(path), 'interpreter': interp}


def preflight(zig, guest_ld, descriptor, *, need_gnu=False):
    host = host_id()
    if (host == SPARK) != (descriptor is not None):
        raise ValueError('--spark-toolchain is required only on Spark')
    check_environment(os.environ)
    info = {'host': host, 'elf_linker': check_linker(guest_ld)}
    if not zig.is_file():
        raise ValueError(f'missing Zig: {zig}')
    if host == SPARK:
        verified = x1.verify_toolchain(descriptor, zig)
        if verified['descriptor']['host'] != SPARK or Path(verified['zig_path']) != zig:
            raise ValueError('wrong X1 host or Zig executable')
        info['x1_fingerprint'] = verified['fingerprint']
    require_std(TARGET)
    if need_gnu:
        require_std(GNU)
    sysroot = Path(command('rustc', '--print', 'sysroot'))
    lld = sysroot / 'lib' / 'rustlib' / host / 'bin' / ('rust-lld.exe' if host == WINDOWS else 'rust-lld')
    if not lld.is_file() or not os.access(lld, os.X_OK):
        raise ValueError(f'missing executable host rust-lld: {lld}')
    if host == SPARK and x1.inspect_elf(lld)['e_machine'] != 183:
        raise ValueError('host rust-lld is not AArch64')
    info['host_rust_lld_sha256'] = sha256(lld)
    if host == WINDOWS:
        info['win_rust_lld_sha256'] = info['host_rust_lld_sha256']
    return lld, info


def wrapper(path, *argv):
    path.write_text('#!/bin/sh\nexec ' + shlex.join(map(str, argv)) + ' "$@"\n', encoding='utf-8')
    path.chmod(0o700)
    return path


def host_link_env(lld, work):
    env = {**os.environ, 'AC741_RUST_LLD': str(lld)}
    if os.name == 'posix':
        # Linux link_driver expects a GNU ld CLI, not the generic rust-lld driver.
        env['ACE_LINUX_ELF_LINKER'] = str(wrapper(work / 'host-ld', lld, '-flavor', 'ld'))
    return env


def cross_tools(zig, work, target):
    tag = 'gnu' if target == GNU else 'musl'
    triple = ZIG_TARGETS[target]
    if os.name == 'nt':
        if any(c in str(zig) for c in '%\r\n"'):
            raise ValueError('Zig path cannot be represented in a Windows command file')
        suffix = '-gnu.cmd' if target == GNU else '.cmd'
        cc, ar = work / ('zig-cc' + suffix), work / ('zig-ar' + suffix)
        cc.write_text(f'@"{zig}" cc -target {triple} %*\n', encoding='ascii')
        ar.write_text(f'@"{zig}" ar %*\n', encoding='ascii')
    else:
        cc = wrapper(work / ('zig-cc-' + tag), zig, 'cc', '-target', triple)
        ar = wrapper(work / ('zig-ar-' + tag), zig, 'ar')
    key = target.replace('-', '_')
    prefix = 'CARGO_TARGET_' + key.upper()
    env = {**os.environ, 'RUSTC_WRAPPER': '', 'RUSTC_WORKSPACE_WRAPPER': '',
           prefix + '_LINKER': str(cc), 'CC_' + key: str(cc), 'AR_' + key: str(ar),
           'CFLAGS_' + key: '-fPIC', 'CRATE_CC_NO_DEFAULTS': '1',
           'ZIG_GLOBAL_CACHE_DIR': str(work / 'zig-cache'),
           'ZIG_LOCAL_CACHE_DIR': str(work / 'zig-local')}
    for name in ('RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', prefix + '_RUSTFLAGS'):
        env.pop(name, None)
    if target == TARGET:
        env[prefix + '_RUSTFLAGS'] = '-C linker-flavor=gcc -C link-self-contained=no'
    return cc, env


def host_features(args, name):
    if os.name != 'posix' or name not in ('ace-linux-hello', 'ace-linux-ac-lang', 'ace-linux-stdlib-prep'):
        return args
    # AArch64's default host-arch feature omits the requested x86 code generator.
    packages = ['-p', 'ace-native'] if name == 'ace-linux-stdlib-prep' else []
    return [*args, *packages, '--features', 'cranelift-codegen/x86']


def archive(path):
    members = x1.verify_x86_64_archive(path)
    if any(row['e_type'] != 1 for row in members):
        raise ValueError(f'non-relocatable member in {path}')
    return {'sha256': sha256(path), 'members': len(members)}
