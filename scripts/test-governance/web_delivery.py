"""Independent Web distribution and real Core recovery receipt admission."""
import hashlib
import json
import re
from pathlib import Path
from governance_io import load, digest

# PLAN-1336: freeze the physical SDK closure independently of each receipt.
WEB_SOURCE_PACKAGES = frozenset("""
a2r-std ace-a2x-core ace-a2x-rust ace-artifacts ace-av ace-av-core ace-core
ace-foreign-contract ace-lowering ace-semantics ace-semantics-contract ace-source-cte
ace-source-query ace-stdlib-native ace-syntax-artifacts ace-syntax-core ace-syntax-grammar
ace-syntax-runtime auto-ace-config auto-ace-session auto-api-contract auto-atom
auto-bindgen auto-cache auto-diagnostics auto-generation-core auto-host-runtime
auto-media-core auto-native-std auto-project-model auto-stdlib-assembly auto-terminal-core auto-text-core
auto-tool-execution auto-val auto-web auto-web-contract shim-metadata
""".split())


def expected_source(name):
    owner = 'auto-web' if name == 'auto-web' else 'auto-lang'
    return owner, 'crates/' + name.removeprefix('ace-')


DISTRIBUTION_IDS = {
    'independent-sdk-tests', 'fresh-install', 'independent-installed-closure',
    'external-fresh-lock', 'external-locked-build', 'fresh-vm-runtime',
    'interrupted-generation-recovered', 'relocated-vm-runtime',
    'wrong-producer-version-public-rejection', 'wrong-producer-version-old-runtime',
    'failed-swap', 'successful-upgrade', 'legacy-three-owner-recovery',
    *(prefix + '-' + step for prefix in ('fresh', 'after-interruption', 'relocated', 'after-failed-swap', 'after-upgrade')
      for step in ('public-generation', 'generated-build', 'generated-locked-replay', 'generated-runtime')),
    *(mode + '-' + step for mode in ('missing-producer-version', 'managed-source-hash', 'missing-managed-receipt')
      for step in ('public-rejection', 'old-runtime')),
    *(mode + '-' + step for mode in ('missing-resource', 'bad-hash', 'bad-version')
      for step in ('rejected', 'old-runtime')),
}


def file_proof(path):
    path = Path(path).resolve()
    return {'path': str(path), 'sha256': hashlib.sha256(path.read_bytes()).hexdigest()}


def read_proof(proof):
    if not isinstance(proof, dict) or not proof.get('path') or not re.fullmatch('[0-9a-f]{64}', proof.get('sha256', '')):
        raise ValueError('missing execution output path/hash')
    raw = Path(proof['path']).read_bytes()
    if hashlib.sha256(raw).hexdigest() != proof['sha256']:
        raise ValueError('execution output identity changed: ' + proof['path'])
    return raw


# 冻结的正式 nextest 人读运行输出（非 TTY 重定向，无 ANSI 控制字符；PASS/FAIL 行带
# 8 空格缩进、Summary 行 5 空格缩进，时长可为 s/ms，可选 ( n/m) 进度前缀；binary 与
# test 全名之间以空白分隔，test 名可含 :: 与参数化后缀，不含空白）。格式漂移（含
# ANSI/控制字符/非法 UTF-8、FAIL/SKIP/LEAK/RETRY/未终态行、缺 binary 或 test 的畸形
# 行）不得被清洗成 PASS（D-910-1/918，独立复审 F-918-01/02/06）。
_PASS_LINE = re.compile(
    r'^\s*PASS(?:\s*\+\s*LEAK)?\s+\[[^\]]*\]'
    r'(?:\s+\(\s*\d+\s*/\s*\d+\))?\s+(\S+)\s+(\S+)\s*$'
)
_TERMINAL_LINE = re.compile(
    r'^\s*(?:PASS(?:\s*\+\s*LEAK)?|FAIL|SKIP|LEAK|RETRY|running)\b'
)
_CONTROL_CHAR = re.compile(r'[\x00-\x08\x0b-\x1f\x7f]')


def execution_ids(raw):
    """解析冻结 nextest 输出为唯一 (binary, test) 执行身份集。

    与原 890 谱系公共解析点同源，按 918 合同加固：重复/畸形/FAIL/未终态/
    summary 不符均精确拒绝，不能以 set 去重或只按 summary 冒绿；同名跨
    binary 是合法不同身份（binary+test 全名）。返回身份集合供调用方按
    独立冻结的 required 集合对账（现 web-independent-tests/1 schema 不携带
    身份集，ID 级对账的 producer/consumer 差额见 PLAN-918 §5.2/§10）。
    """
    text = raw.decode('utf-8', errors='replace')
    ids = []
    for line in text.splitlines():
        if _CONTROL_CHAR.search(line) or '\ufffd' in line:
            raise ValueError('ANSI/control/invalid-UTF8 characters in test execution output')
        match = _PASS_LINE.match(line)
        if match:
            ids.append(match.group(1) + '\t' + match.group(2))
            continue
        if line and _TERMINAL_LINE.match(line):
            raise ValueError('malformed/ambiguous test execution line: ' + line[:120])
    if not ids:
        raise ValueError('no actual test executions in log')
    if len(ids) != len(set(ids)):
        raise ValueError('duplicate actual test execution identity')
    summaries = re.findall(r'Summary\s+\[[^\]]+\]\s+(\d+) tests? run:\s+(\d+) passed', text)
    if not any(int(run) == int(passed) == len(ids) for run, passed in summaries):
        raise ValueError('summary executed/passed totals differ from actual unique executions')
    return set(ids)


def validate_distribution_receipt(receipt, path, source_roots=None):
    """A banner alone cannot certify fresh/locked/relocation/recovery delivery."""
    path = Path(path).resolve()
    if (receipt.get('schema') != 'web-repository-distribution/1' or receipt.get('outcome') != 'pass'
            or receipt.get('candidate') is not False or receipt.get('pending') or receipt.get('error')):
        raise ValueError('partial/failed/unfrozen Web distribution receipt')
    rows = receipt.get('checks', [])
    ids = [r['id'] for r in rows]
    if len(ids) != len(set(ids)) or not DISTRIBUTION_IDS.issubset(ids):
        raise ValueError('missing/duplicate required distribution execution')
    if receipt.get('summary') != {'executed': len(rows), 'passed': len(rows), 'failed': 0, 'pending': 0}:
        raise ValueError('distribution executed/passed totals differ')
    def file_identity(file, expected):
        file = Path(file)
        if not re.fullmatch('[0-9a-f]{64}', expected or '') or hashlib.sha256(file.read_bytes()).hexdigest() != expected:
            raise ValueError('distribution output identity differs: ' + str(file))
        return file
    for row in rows:
        if row.get('status') != 'PASS': raise ValueError('required distribution check failed/unexecuted')
        detail_only = (row['id'].endswith('runtime') or row['id'] in
                       ('independent-installed-closure', 'interrupted-generation-recovered', 'legacy-three-owner-recovery'))
        reuse = row['id'] == 'independent-sdk-tests' and 'reused_receipt' in row.get('detail', {})
        if not detail_only and not reuse:
            expected = 2 if row['id'] in ('failed-swap', 'missing-resource-rejected', 'bad-hash-rejected', 'bad-version-rejected') else 1 if row['id'].endswith('public-rejection') else 0
            if (not isinstance(row.get('command'), list) or not row['command']
                    or not all(isinstance(v, str) and v for v in row['command'])
                    or row.get('exit') != expected or row.get('expected_exit') != expected
                    or not row.get('log')):
                raise ValueError('distribution command result differs from original oracle')
            file_identity(row['log'], row.get('log_sha256'))
        detail = row.get('detail', {})
        if row['id'].endswith(('runtime',)):
            if (detail.get('exact_json') != 890 or detail.get('shutdown') != 202 or detail.get('exit') != 0
                    or detail.get('port_released') is not True or not re.fullmatch('[0-9a-f]{64}', detail.get('binary_sha256', ''))):
                raise ValueError('distribution runtime did not prove exact response/shutdown/release')
            file_identity(path.parent / 'logs' / (row['id'] + '.log'), detail.get('log_sha256'))
    by_id = {r['id']: r for r in rows}
    install_command = by_id['fresh-install']['command']
    source = Path(install_command[install_command.index('--source') + 1])
    manifest = json.loads((source / 'source-manifest.json').read_text(encoding='utf-8'))
    file_map_hash = hashlib.sha256(json.dumps(manifest['files'], sort_keys=True, separators=(',', ':')).encode()).hexdigest()
    if (manifest.get('schema') != 'web-source/1' or manifest.get('candidate') is not False
            or manifest.get('sources') != receipt.get('sources')
            or manifest.get('source_sha256') != receipt.get('source_sha256') or file_map_hash != receipt.get('source_sha256')):
        raise ValueError('distribution source cohort differs')
    packages = manifest.get('source_closure', {}).get('packages', [])
    names = [p['name'] for p in packages]
    if (len(names) != len(set(names)) or set(names) != WEB_SOURCE_PACKAGES
            or by_id['independent-installed-closure'].get('detail', {}).get('local_packages') != len(names)):
        raise ValueError('independent installed source closure missing/duplicated/different')
    for package in packages:
        if (package['source_repo'], package['source_path']) != expected_source(package['name']):
            raise ValueError('distribution package source owner/path differs')
    if source_roots is not None:
        import subprocess
        scopes = {'auto-lang': ['Cargo.toml', 'stdlib/auto', 'stdlib/assembly-providers.json', 'docs/schema/aura.at',
                               *manifest['source_closure']['root_inputs'], 'vendor/autodown-test-parser',
                               # examples/ui corpus moved to auto-ui repo (PLAN-007 T-03); scope keeps
                               # lang-owned inputs only.
                               'LICENSE'],
                  'auto-web': ['Cargo.toml', 'Cargo.lock', '.config', 'scripts',
                               'test/fixtures/standalone-consumer', 'README.md', 'LICENSE']}
        for package in manifest['source_closure']['packages']:
            scopes[package['source_repo']].append(package['source_path'])
        for name, paths in scopes.items():
            root = source_roots[name]
            changed = subprocess.check_output(['git', '-C', str(root), 'diff', '--name-only',
                                               manifest['sources'][name], '--', *paths])
            added = subprocess.check_output(['git', '-C', str(root), 'ls-files', '--others',
                                             '--exclude-standard', '--', *paths])
            if changed.strip() or added.strip():
                raise ValueError('distribution payload inputs differ from the selected current owner: ' + name)
    for name, record in manifest['files'].items():
        selected = (source / name).resolve()
        if not selected.is_relative_to(source.resolve()): raise ValueError('distribution source escapes payload')
        file_identity(selected, record['sha256'])
        if selected.stat().st_size != record['bytes']: raise ValueError('distribution source size differs')
    tested = by_id['independent-sdk-tests']
    if 'command' in tested:
        test_log = Path(tested['log'])
    else:
        reused = tested.get('detail', {})
        previous = file_identity(reused['reused_receipt'], reused['sha256'])
        previous = json.loads(previous.read_text(encoding='utf-8'))
        sdk_files = {name.removeprefix('sdk/'): value for name, value in manifest['files'].items() if name.startswith('sdk/')}
        sdk_hash = hashlib.sha256(json.dumps(sdk_files, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
        if (previous.get('schema') != 'web-independent-tests/1' or previous.get('outcome') != 'pass'
                or previous.get('passed') != 217 or previous.get('original_skipped') != 2
                or previous.get('sdk_inputs_sha256') != sdk_hash
                or previous.get('config_sha256') != manifest['files']['sdk/.config/nextest.toml']['sha256']):
            raise ValueError('reused SDK execution source/config identity differs')
        file_identity(previous['log'], previous['log_sha256'])
        test_log = Path(previous['log'])
    raw = test_log.read_bytes()
    if (not re.search(r'Summary\s+\[[^\]]+\]\s+217 tests run: 217 passed, 2 skipped', raw.decode('utf-8', errors='replace'))
            or len(execution_ids(raw)) != 217):
        raise ValueError('independent SDK actual test IDs/original ignored execution differs')
    legacy = by_id['legacy-three-owner-recovery']['detail']
    legacy_path = file_identity(legacy['receipt'], legacy['sha256'])
    legacy = json.loads(legacy_path.read_text(encoding='utf-8'))
    legacy_ids = {r['id'] for r in legacy.get('checks', [])}
    required_legacy = {'old-core-locked-build', 'new-core-locked-build', 'old-core-install', 'new-core-install',
        'old-installed-runtime', 'new-installed-runtime', *(f'after-{phase}-failure-old-runtime' for phase in ('prepare', 'verify', 'swap'))}
    if (legacy.get('schema') != 'web-legacy-upgrade/1' or legacy.get('outcome') != 'pass'
            or not required_legacy.issubset(legacy_ids) or len(legacy_ids) != len(legacy['checks'])
            or any(r.get('status') != 'PASS' for r in legacy['checks'])):
        raise ValueError('old/new Core upgrade or actual recovery consumption missing')
    for row in legacy['checks']:
        command_required = row['id'].startswith('archive-') or row['id'].endswith('-core-locked-build')
        if command_required and (not isinstance(row.get('command'), list) or not row['command']
                                 or row.get('exit') != 0 or not row.get('log')):
            raise ValueError('legacy source/build command proof missing or unsuccessful')
        if command_required or row['id'].endswith('runtime'):
            if not row.get('log'): raise ValueError('legacy execution output missing')
            file_identity(row['log'], row.get('log_sha256'))
        if row['id'].endswith('-core-install') and not re.fullmatch('[0-9a-f]{64}', row.get('manifest_sha256', '')):
            raise ValueError('legacy install identity missing')
        if row['id'].endswith('runtime') and (row.get('exact_json') != 'legacy-890' or row.get('shutdown') != 202
                or row.get('exit') != 0 or row.get('port_released') is not True
                or not re.fullmatch('[0-9a-f]{64}', row.get('binary_sha256', ''))):
            raise ValueError('legacy recovery did not prove real response/shutdown/release')
    legacy_by_id = {r['id']: r for r in legacy['checks']}
    old_sources = {'auto-lang': '674871e2a3bcc1a9cf594ac7446f3c1d1129ecbb',
                   'auto-man': 'e6cc06fbc496f366edde7929abfd49254ec13647'}
    # The immutable transaction artifact's revision identifies that script,
    # not the independently built current Man Core CLI and its dependency lock.
    consumers = receipt.get('consumer_sources', {})
    if set(consumers) != {'auto-man'} or not re.fullmatch('[0-9a-f]{40}', consumers['auto-man']):
        raise ValueError('current Core CLI consumer source missing')
    new_sources = {**receipt['sources'], **consumers}
    if source_roots is not None:
        if 'auto-man' not in source_roots:
            raise ValueError('current Core CLI consumer owner missing')
        root = source_roots['auto-man']
        scopes = ['Cargo.toml', 'Cargo.lock', 'core', 'crates', 'scripts', 'LICENSE']
        changed = subprocess.check_output(['git', '-C', str(root), 'diff', '--name-only', consumers['auto-man'], '--', *scopes])
        added = subprocess.check_output(['git', '-C', str(root), 'ls-files', '--others', '--exclude-standard', '--', *scopes])
        if changed.strip() or added.strip():
            raise ValueError('current Core CLI consumer inputs differ')
    if legacy_by_id['old-core-install'].get('sources') != old_sources or legacy_by_id['new-core-install'].get('sources') != new_sources:
        raise ValueError('legacy/new Core producer cohort differs')
    snapshots = legacy.get('snapshots', [])
    expected_snapshots = {(repo, revision) for cohort in (old_sources, new_sources) for repo, revision in cohort.items()}
    if {(s['repo'], s['revision']) for s in snapshots} != expected_snapshots or len(snapshots) != 5:
        raise ValueError('legacy source/history restoration identities missing or duplicate')
    for snapshot in snapshots:
        file_identity(snapshot['archive'], snapshot['archive_sha256'])
        label = Path(snapshot['path']).parent.name
        archive_id = 'archive-' + label + '-' + snapshot['repo']
        archive = legacy_by_id.get(archive_id, {})
        if (label not in ('old', 'new') or archive.get('exit') != 0 or not archive.get('command')
                or snapshot['revision'] not in archive['command'] or snapshot['archive'] not in archive['command']):
            raise ValueError('legacy archive lacks its actual revision-bound producer command')
    return True
