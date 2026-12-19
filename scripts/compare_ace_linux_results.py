#!/usr/bin/env python3
"""Offline PLAN-1397 H4 verification. Never execute anything from a handoff.

python3 -B scripts/compare_ace_linux_results.py --language inputs.json \
    --stdlib stdlib.json --index H4.json [--pair pilot/language] [--out report.json]

The independently supplied index has revision, generation and receipts. Each receipt
has producer (W/S), batch (base/pilot/lang-01..12/stdlib), stage, generation,
round (1-based), exit, input_sha256, manifest, manifest_sha256, result, result_sha256.
Paths point to manifest.json and result.json below the index directory. Keep the
respective plan JSON next to its manifest and raw observations next to result.json.
For full verification pass --index-sha256, --language-sha256 and --stdlib-sha256
from independently exchanged file digests, including final newlines. Each receipt
must include streams_sha256 (computed by streams_sha256 on the original output
directory). The generation is the VM's resolved /run/current-system path.
Retries require previous_result_sha256
and a nonempty reason. A changed input, manifest or VM needs its own index.
Input hashes are the language document's input_sha256 for base, the batch's
input_sha256 for /3 and the literal SpecDoc file digest for /4. Bundle admission
and ELF/tool inspection occur before execution and are separate from this audit.
"""
import argparse
import base64
import hashlib
import json
from pathlib import Path, PurePosixPath
import re

import ace_linux_inputs as inputs
import ace_linux_suite as suite
from ace_linux_resources import checked_stderr
from prepare_ace_linux import expected_tests


COMMON = ('hello', 'repl', 'discover', 'tests')
BATCHES = tuple(f'lang-{n:02}' for n in range(1, 13))
ROUTES = ('av', 'ac', 'a2r', 'a2c')
LANG_KEY = ('module', 'case', 'check', 'backend')
STD_KEY = ('id', 'backend')
ERRORS = (ValueError, OSError, KeyError, IndexError, TypeError, AttributeError, OverflowError)


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def equal(got, want, field):
    # In particular, bool and int must not compare equal.
    if json.dumps(got, sort_keys=True, allow_nan=False) != json.dumps(want, sort_keys=True, allow_nan=False):
        raise ValueError(f'{field}: got {str(got)[:180]!r}, expected {str(want)[:180]!r}')


def fields(row, expected):
    for k, v in expected.items():
        require(k in row, f'missing {k}')
        equal(row[k], v, k)


def checked_digest(value, label):
    require(isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value), f'invalid {label} SHA-256')
    return value


def read(path, digest=None):
    if digest is not None:
        equal(suite.sha256(path), digest, path.name + ' SHA-256')
    return suite._read_document(path)


def child(root, rel):
    return suite.local_path(root.joinpath(*suite._relative_parts(rel)))


def streams_sha256(directory):
    root = Path(directory).resolve()
    items = {}
    for path in root.iterdir():
        if path.name != 'result.json':
            require(path.is_file() and not path.is_symlink(), f'unexpected output {path.name}')
            items[path.name] = suite.sha256(path)
    return inputs.digest(items)


def ordered(rows, names):
    keys = [tuple(row[k] for k in names) for row in rows]
    require(keys and len(keys) == len(set(keys)), f'empty/duplicate {names}')
    return keys


def streams(root, tag):
    return tuple(child(root, f'{tag}.{part}').read_bytes() for part in ('stdout', 'stderr'))


def decode(encoded):
    return base64.b64decode(encoded, validate=True)


def stream_hash(data):
    return hashlib.sha256(data).hexdigest()


def diagnostic(want, stage, code, text):
    equal(want['kind'], 'error', 'completion')
    equal(stage, want['stage'], 'diagnostic stage')
    if want['code'] is not None:
        equal(code, want['code'], 'diagnostic code')
    msg = want.get('message')
    if msg is not None:
        if msg['kind'] == 'exact':
            equal(text, msg['text'], 'diagnostic text')
        else:
            require(msg['kind'] == 'contains' and msg['text'] in text, f'diagnostic message: {msg!r}')
    return ('diagnostic', stage, code, text)


def nodes(expect, observed):
    for name, texts in expect.get('nodes') or []:
        matches = [node for node in observed if node['name'] == name]
        require(len(matches) == 1, f'node {name}')
        equal([x['value'] for x in matches[0]['view']['texts']], texts, name)


def av_source_hash(plan):
    # For a project the inventory binds the complete source set, including
    # the entry; the single-file worker instead reports FNV-1a of the bytes.
    if plan.get('project'):
        return plan['origin_source_sha256']
    value = 0xcbf29ce484222325
    for byte in plan['source_text'].encode():
        value = ((value ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f'{value:016x}'


def verify_console(step, out, err, *, collections):
    if collections:
        require(step.get('console') is None and not out and not err, 'unexpected collections console')
        return
    console = step.get('console')
    require(isinstance(console, dict), 'missing AV console')
    fields(console, {'schema': 'av.console-capture/1', 'mir_lowering': '11',
                     'stdout_present': True, 'stderr_present': True,
                     'stdout_truncated': False, 'stderr_truncated': False})
    require(len(out) + len(err) <= 1 << 20, 'oversized AV console')
    for key, data in (('stdout_b64', out), ('stderr_b64', err)):
        equal(console.get(key), base64.b64encode(data).decode(), 'AV console ' + key)


def av_result(plan, row, out, err):
    req, resp = row['request'], row['response']
    fields(row, {'exit': 0})
    identity = {k: v for k, v in req.items() if k != 'request_hash'}
    actual_hash = stream_hash(json.dumps(identity, sort_keys=True, separators=(',', ':')).encode())
    fields(req, {'source_path': plan['virtual_path'], 'entry': plan['entry'], 'recipe': plan['recipe'],
                 'steps': [{'op': 'run'}], 'caps': plan['caps'], 'request_hash': actual_hash})
    require(decode(req['source_b64']) == plan['source_text'].encode(), 'AV entry source')
    project = plan.get('project')
    expected = None if not project else {
        'entry_path': project['entry_path'],
        'files': [{'path': f['path'], 'source_b64': base64.b64encode(f['text'].encode()).decode()}
                  for f in project['files']]}
    equal(req.get('project'), expected, 'AV siblings')
    for k, names in [('foreign', ('kind', 'provider')), ('import_module', ('path',))]:
        equal(k in req, k in plan, k)
        if k in plan:
            fields(req[k], {name: plan[k][name] for name in names})
    require(re.fullmatch('[0-9a-f]{64}', req['nonce']), 'AV nonce')
    fields(resp, {'schema': 'avworker/1', 'nonce': req['nonce'], 'request_hash': actual_hash})
    version = 'av.collections/1' if plan['recipe'] == 'ac-av/collections-source-run-v1' else 'av.closures/1'
    fields(resp['ok'], {'recipe': plan['recipe'], 'av_core_version': version, 'worker_version': 'avworker/1.0'})
    step, = resp['ok']['steps']
    fields(row, {k: step.get(k) for k in ('outcome', 'value', 'channel', 'trap')})
    fields(step, {'op': 'run', 'source_hash': av_source_hash(plan)})
    verify_console(step, out, err, collections=version == 'av.collections/1')
    exp = plan['expect']
    want = (exp['stdout'] or {}).get('text', '').encode()
    if plan.get('python_reference'):
        reference = row['python_reference']
        equal(reference['exit'], 0, 'live reference exit')
        require(out == decode(reference['stdout_b64']), 'live reference differs from guest')
        actual, declared = out.decode().splitlines(), want.decode().splitlines()
        require(len(actual) == len(declared), 'reference line count')
        for a, b in zip(actual, declared):
            distance = suite._f32_ulp_distance(a, b)
            require(a == b or (distance is not None and distance <= 1), 'reference exceeds one ULP')
    else:
        require(out == want, 'AV stdout')
    require(err == (exp['stderr'] or {}).get('text', '').encode(), 'AV stderr')
    error = step.get('language_error') or {}
    if plan.get('error_kind'):
        equal(error.get('kind'), plan['error_kind'], 'language error kind')
    if plan.get('error_span'):
        span = error.get('span') or step['source_span']
        equal([span['start'], span['end']], plan['error_span'], 'language error span')
    completion = exp['completion']
    if completion['kind'] == 'error':
        if step['outcome'] == 'trap':
            return diagnostic(completion, 'run', step['trap'], step['trap'])
        equal(step['outcome'], 'diag', 'AV outcome')
        d = step['diag']
        return (d['stage'], diagnostic(completion, suite._av_corpus_stage(d['stage']), d['code'], d['message']))
    require(step['outcome'] in ('success', 'exit'), 'AV success')
    if exp['exit'] is not None:
        equal(step['value'], exp['exit'], 'AV exit')
    if exp.get('av_channel'):
        equal(step['channel'], exp['av_channel'], 'AV channel')
        if exp['av_channel'] == 'unit':
            equal(step.get('value'), None, 'unit payload')
        if exp['av_channel'] == 'value':
            require(type(step.get('value')) is int, 'missing AV value payload')
    if exp.get('result'):
        equal(step['value_text'], exp['result']['text'], 'AV result')
    if exp.get('trace'):
        equal(''.join(step['trace']), exp['trace']['text'], 'AV trace')
    nodes(exp, step.get('nodes'))
    return ('run', step['outcome'], step.get('channel'), step.get('value'), step.get('value_text'))


def native_stdout(plan, row, out):
    # native-scheduler-and-unwind.md §3: independent mailboxes have no
    # inter-task stdout order. Require both events once; AV stays ordered.
    if plan['case'] != 'av.parity.1090.typed-handle-return':
        return out
    fields(plan, {'module': '17_async', 'check': 'ac-direct', 'backend': 'ac-direct',
                  'source_sha256': '6c4653d23c319a1e0dd7cfddbb69f3a3c21cb6e3517032e8dea04dee758be479'})
    fields(plan['expect'], {'stdout': None, 'exit': 42})
    fields(row, {'arm': 'sched', 'exit': 42})
    require(out in (b'one\ntwo\n', b'two\none\n'), 'typed handles must each print once')
    return b'one\ntwo\n'


def native_error(code, raw, nonce):
    # config.rs::language_run_error. The exit audit can intervene between
    # the message and the nonce; never accept EPOCH as a diagnostic.
    if code != suite.LANG_ERROR_EXIT_CODE or not nonce:
        return None
    lines = [line.rstrip() for line in raw.split(b'\n') if line.rstrip()]
    if not lines or lines.pop() != (suite.LANG_ERROR_TRAILER_PREFIX + nonce).encode():
        return None
    for line in reversed(lines):
        for prefix in (suite.LANG_ERROR_PREFIX.encode(), b'sched: '):
            if line.startswith(prefix):
                return line[len(prefix):].decode('utf8', 'replace')
    raise ValueError('native error without diagnostic')


def native_result(plan, row, out, err, raw, index):
    exp, prep = plan['expect'], plan['prepared']
    fields(prep, {'target': 'x86_64-unknown-linux-gnu', 'abi': 'sysv-x64/priv-i32-bool-v1'})
    code = row['posix_exit']
    require(type(code) is int and 0 <= code <= 255, 'AC process failure')
    nonce = prep['lang_nonce_hex']
    seed = stream_hash(f"plan1181|{plan['case']}|{index}".encode())
    link = int.from_bytes(bytes.fromhex(seed)[:8], 'little') | (1 << 63)
    equal(nonce, f'{link:016x}', 'AC link nonce')
    trap, frame, guest = suite._language_transport(code, raw, nonce)
    wide, mismatch, guest = suite._language_wide_exit(code, guest, nonce)
    require(mismatch is None and guest == err, f'AC authenticated stderr: {mismatch}')
    value = code if wide is None else wide
    fields(row, {'exit': value, 'arm': prep['arm'], 'trap': trap,
                 'result_channel': frame[0] if frame else None})
    error = native_error(code, raw, nonce if prep['lang_error'] or prep['arm'] == 'sched' else None)
    if error is not None:
        return diagnostic(exp['completion'], 'run', 'lang.error', error)
    if trap is not None:
        return diagnostic(exp['completion'], 'run', trap, f'native language runtime trap ({trap})')
    equal(exp['completion']['kind'], 'success', 'AC outcome')
    if exp['av_channel']:
        equal(code, 0, 'AC POSIX exit')
        equal(frame, [exp['av_channel'], exp['result']['text']], 'AC result')
    else:
        require(frame is None, 'unexpected AC result frame')
        equal(value, exp['exit'], 'AC scalar exit')
    for key, data in [('stdout', out), ('stderr', err)]:
        if exp.get(key):
            require(data == exp[key]['text'].encode(), f'AC {key}')
    nodes(exp, row.get('nodes'))
    return ('run', value, frame, prep['arm'], prep['target'], prep['abi'])


def prepared_failure(plan, row):
    p, comp = plan['prepared'], plan['expect']['completion']
    equal(row['outcome'], 'diagnosed', 'non-executable outcome')
    if p['status'] == 'diagnosed':
        ac = plan['backend'] == 'ac-direct'
        d = p['source_error' if ac else 'diagnostics']
        equal(d['schema'], ('mn' if ac else 'a2x') + '.source-diagnostic/1', 'diagnostic schema')
        equal(d['source_sha256'], suite._diagnostic_source_bound(plan, d), 'diagnostic source')
        i = d.get('primary', 0)
        require(type(i) is int and 0 <= i < len(d['causes']), 'diagnostic primary')
        cause = d['causes'][i]
        raw, code = cause['stage'], cause['code']
        if code == 'mn.unsupported.capture':
            equal(raw, 'verify', 'capture stage')
        stage = suite._mn_corpus_stage(raw, code) if ac else suite._corpus_stage(raw)
        return (raw, d['source_sha256'], diagnostic(comp, stage, code, cause['message']))
    require(plan['backend'] == 'a2r' and p['status'] == 'build_error'
            and p['stage'] in ('lowering', 'frontend', 'compile'), 'unclassified preparation failure')
    stage, code = suite._a2r_backend_outcome(p['stage'], p['detail'])
    return (p['stage'], diagnostic(comp, stage, code, p['detail']))


def language_cell(plan, row, outdir, idx):
    fields(row, {k: plan[k] for k in ('recipe', 'source_sha256', 'origin_source_sha256', 'oracle_sha256')})
    fields(row, {'platform': suite.TARGET})
    p, backend = plan['prepared'], plan['backend']
    if plan['state'] == 'SKIP':
        fields(row, {'result': 'SKIP', 'skip': plan['skip'], 'wall_seconds': 0.0})
        equal(p['status'], 'skipped', 'SKIP preparation')
        return ('SKIP', row['skip'])
    fields(row, {'result': 'PASS', 'mismatches': []})
    require(plan['state'] == 'RUN' and 'skip' not in row, 'unexpected skip')
    if backend != 'av' and p['status'] != 'ready':
        return prepared_failure(plan, row)
    tag = f'lang-{idx:03d}-{backend}'
    out, err = streams(outdir, tag)
    fields(row, {'stdout_bytes': len(out), 'stderr_bytes': len(err)})
    if backend == 'av':
        fields(p, {'status': 'native_worker', 'worker': suite.AV_WORKER_BINARY})
        worker_err = child(outdir, tag + '.worker.stderr').read_bytes()
        obs = (av_result(plan, row, out, err), stream_hash(worker_err))
        if plan.get('python_reference'):
            obs += (stream_hash(decode(row['python_reference']['stderr_b64'])),)
    else:
        equal(row['artifact'], p['artifact'], 'artifact')
        exp = plan['expect']
        if backend == 'ac-direct':
            obs = native_result(plan, row, out, err, child(outdir, tag + '.raw.stderr').read_bytes(), idx)
            if obs[:3] == ('diagnostic', 'run', 'lang.error'):
                # Nonce authenticated above, remove only the verified trailer.
                err = err.rstrip().rsplit(b'\n', 1)[0] + b'\n'
            out = native_stdout(plan, row, out)
            err = checked_stderr(err, required=p['arm'] in ('collections', 'closures'))
        elif exp['completion']['kind'] == 'error':
            require(backend == 'a2r' and type(row['exit']) is int and 0 < row['exit'] <= 255,
                    'A2R program exit')
            detail = f"stage=run: exit {row['exit']}: stdout={out.decode()!r} stderr={err.decode()!r}"
            obs = diagnostic(exp['completion'], 'run', 'a2x.program-exit', detail)
        else:
            require(backend == 'a2r', 'unknown backend')
            equal(row['exit'], 0 if exp['exit'] is None else exp['exit'], 'A2R exit')
            equal(out.decode(), (exp['stdout'] or {}).get('text', ''), 'A2R stdout')
            equal(err.decode().rstrip(), (exp.get('stderr') or {}).get('text', '').rstrip(), 'A2R stderr')
            obs = ('run', row['exit'])
    return (obs, stream_hash(out), stream_hash(err))


def stdlib_rows(spec):
    rows = []
    for case in spec['cases']:
        for backend in case['backends']:
            entry = case.get('entry', 'main')
            rows.append({'id': case['id'], 'bucket': case['bucket'], 'mode': case.get('mode', 'sys'),
                         'entry': 'd_main' if entry == 'main' and backend != 'ac-direct' else entry,
                         'caps': case.get('caps', []), 'backend': backend, 'expect': case['expect'],
                         'source_text': case['source'], 'source_sha256': stream_hash(case['source'].encode()),
                         'peer': case.get('peer'), 'status': 'ready'})
    ordered(rows, STD_KEY)
    return rows


def stdlib_cell(plan, row, outdir, idx):
    fields(row, {'result': 'PASS', 'bucket': plan['bucket'], 'source_sha256': plan['source_sha256']})
    backend = plan['backend']
    out, err = streams(outdir, f"std-{idx:03d}-{plan['id']}-{backend}")
    if backend == 'ac-direct' and plan['id'] in ('core_file_ops', 'net_http_loopback'):
        err = checked_stderr(err, case=plan['id'])
    else:
        require(not err, 'unexpected stdlib stderr')
    if backend in ('av', 'ac-direct'):
        require(not out, 'unexpected stdlib stdout')
    require(not row.get('detail'), 'unexpected stdlib failure detail')
    want = plan['expect']
    require(set(want) in ({'value'}, {'exit'}), 'unsupported stdlib expectation')
    value = want.get('value', want.get('exit'))
    equal(row['exit'], value if backend == 'ac-direct' else 0, 'stdlib exit')
    if backend == 'av':
        fields(row['av_obj'], {'status': 'ok', 'value': value})
        require(row['av_obj']['kind'] in ('success', 'exit'), 'unexpected AV stdlib outcome')
    elif backend in ('a2py', 'a2r'):
        allowed = [f'value:{value}']
        if backend == 'a2py':
            allowed.append(str(value))
        require(out.decode().splitlines() in [[item] for item in allowed], 'stdlib stdout')
    else:
        equal(backend, 'ac-direct', 'stdlib backend')
    if plan.get('peer'):
        peer = plan['peer']
        require('error' not in row['peer'], 'HTTP peer error')
        fields(row['peer'], {'kind': 'http_canned', 'connections': 1, 'requests': [
            {'request_line': 'GET / HTTP/1.1', 'status': peer['status'], 'body': peer['body']}]})
    else:
        require(not row.get('peer'), 'unexpected peer')
    return ('run', row['exit'], value, stream_hash(out), stream_hash(err), row.get('peer'),
            row['av_obj']['kind'] if backend == 'av' else None)


def corpus_stage(stage, batch, doc, spec, manifest, folder, result, outdir):
    lang = stage == 'language'
    name = suite.LANGUAGE_PLAN if lang else suite.STDLIB_PLAN
    plan_hash = manifest['files'][name]
    require(isinstance(plan_hash, str) and plan_hash, 'missing plan SHA-256')
    plan = read(child(folder, name), plan_hash)
    equal(plan['schema'], f'ace-linux-{stage}-plan/1', 'plan schema')
    actual = result[stage]
    rows = plan['rows']
    key = LANG_KEY if lang else STD_KEY
    keys = ordered(rows, key)
    equal(ordered(actual['results'], key), keys, 'result keys')
    if lang:
        want = inputs.batch_rows(doc, batch)
        provider_names = {r['foreign']['provider'] for r in want if r.get('foreign') and r['state'] == 'RUN'}
        crates = {'py': 'py-bridge-crate', 'f0_text': 'f0-text-crate'}
        expected_locks = sorted(crates[name] for name in provider_names if name in crates)
        equal(sorted(manifest['tools']['provider_locks']), expected_locks, 'required provider locks')
        inputs.compare_rows(want, rows)
        equal(keys, ordered(want, key), 'producer order')
        equal(plan['expected_cells'], [list(k[1:]) for k in keys], 'plan grid')
        meta = doc['batches'][batch]
        cases = meta['args'] if meta['selector'] == '--language-cases' else []
        modules = sorted({k[0] for k in keys})
        fields(plan, {'suite_sha256': doc['suite_sha256'], 'modules': modules, 'cases_filter': cases})
        fields(actual, {'suite_sha256': doc['suite_sha256'], 'modules': modules})
        skipped = sum(r['state'] == 'SKIP' for r in want)
        counts = {'total': len(rows), 'PASS': len(rows) - skipped, 'SKIP': skipped, 'FAIL': 0}
        fields(manifest['language_corpus'], {'modules': modules, 'cases_filter': cases,
               'selected_checks': len(rows), 'active_checks': counts['PASS'], 'skipped_checks': skipped})
    else:
        want = stdlib_rows(spec)
        equal(keys, ordered(want, key), 'stdlib spec keys')
        counts = {'total': len(rows), 'PASS': len(rows), 'FAIL': 0}
        fields(manifest['stdlib'], {'total_rows': len(rows), 'ready_rows': len(rows), 'error_rows': 0})
    observations = {}
    for idx, (cell, plan_row, obs) in enumerate(zip(keys, rows, actual['results'])):
        try:
            prep = plan_row['prepared'] if lang else plan_row
            if prep['status'] == 'ready' and cell[-1] != 'av':
                artifact = manifest['files'][prep['artifact']]
                if lang:
                    equal(prep['artifact_sha256'], artifact, 'artifact hash')
            if lang:
                record = language_cell(plan_row, obs, outdir, idx)
            else:
                fields({'peer': None, **plan_row}, want[idx])
                record = stdlib_cell(plan_row, obs, outdir, idx)
            observations[cell] = record
        except ERRORS as e:
            raise ValueError(f'{cell}: {e}') from e
    require(counts['PASS'] > 0, 'zero executions')
    equal(actual['counts'], counts, 'result counts')
    return observations


def public_stage(stage, manifest, result, outdir):
    observed = {}
    if stage == 'hello':
        equal(ordered(result['hello'], ('route',)), [(r,) for r in ROUTES], 'Hello routes')
        for row in result['hello']:
            route = row['route']
            fields(row, {'exit': 0, 'result': 'PASS'})
            require(streams(outdir, route) == (b'Hello, world!\n', b''), f'{route} Hello output')
            observed[(route,)] = 0
        fields(read(child(outdir, 'av-summary.json')), {'outcome': 'success', 'entry_value': 0})
    if stage in ('repl', 'tests'):
        expected = {'state-and-recovery': b'14\n42\ntrue\n42\nn = 41\nsession reset\n4\n', 'eof': b'5\n'}
        equal(ordered(result['repl'], ('name',)), [(k,) for k in expected], 'REPL names')
        for row in result['repl']:
            name = row['name']
            fields(row, {'result': 'PASS', 'exit': 0})
            out, err = streams(outdir, f'repl-{name}')
            require(out == expected[name], f'REPL stdout {name}')
            require(not err if name == 'eof' else b'bind/source.undefined' in err, f'REPL stderr {name}')
            observed[(name,)] = stream_hash(err)
    if stage in ('discover', 'tests'):
        raw, err = streams(outdir, 'discover')
        names = [line[:-6] for line in raw.decode().splitlines() if line.endswith(': test')]
        require(not err and names, 'empty or failed discovery')
        equal(sorted(names), manifest['tests'], 'raw discovery')
        fields(result, {'discovered': names, 'selected': names})
        observed[('discovered',)] = sorted(names)
        if stage == 'discover':
            equal(result['tests'], [], 'discovery tests')
        else:
            equal(ordered(result['tests'], ('name',)), [(k,) for k in names], 'test identities')
            for i, row in enumerate(result['tests']):
                fields(row, {'result': 'PASS', 'exit': 0})
                out, err = streams(outdir, f'{i:02d}')
                require(not err, f"unexpected libtest stderr {row['name']}")
                require(f"test {row['name']} ... ok".encode() in out
                        and out.count(b'1 passed; 0 failed; 0 ignored;') == 1, f"libtest {row['name']}")
                observed[(row['name'],)] = 0
    require(observed, f'unknown or empty stage {stage}')
    return observed


def selection(single, pair):
    if single or pair:
        keys = [tuple(single.split('/'))] if single else [(p, *pair.split('/')) for p in ('W', 'S')]
        for producer, batch, stage in keys:
            require(producer in ('W', 'S') and batch in ('base', 'pilot', *BATCHES, 'stdlib'),
                    'unknown producer/batch')
            require(stage in COMMON or (stage == 'language' and batch in ('pilot', *BATCHES))
                    or (stage == batch == 'stdlib'), 'invalid stage')
        return set(keys)
    mandatory = {(batch, s) for batch in ('base', 'pilot', BATCHES[0]) for s in COMMON}
    mandatory.update((batch, 'language') for batch in ('pilot', *BATCHES))
    mandatory.add(('stdlib', 'stdlib'))
    return {(p, b, s) for p in ('W', 'S') for b, s in mandatory}


def group_receipts(receipts, required, full):
    grouped = {}
    extra = {(p, b, s) for p in ('W', 'S') for b in (*BATCHES, 'stdlib') for s in COMMON} if full else set()
    for r in receipts:
        key = r['producer'], r['batch'], r['stage']
        require(key in required or key in extra, f'unexpected receipt {key}')
        rounds = grouped.setdefault(key, {})
        n = r['round']
        require(type(n) is int and n > 0 and n not in rounds, f'invalid/duplicate round {key}: {n}')
        rounds[n] = r
    require(required <= grouped.keys(), f'missing receipts {sorted(required - grouped.keys())}')
    for key, rounds in grouped.items():
        require(sorted(rounds) == list(range(1, len(rounds) + 1)), f'non-contiguous rounds {key}')
        for n in range(2, len(rounds) + 1):
            cur, prev = rounds[n], rounds[n - 1]
            equal(cur['previous_result_sha256'], prev['result_sha256'], 'replay predecessor')
            require(isinstance(cur.get('reason'), str) and cur['reason'].strip(), f'missing replay reason {key}')
    return grouped


def common_identity(manifest):
    names = (*suite.BINARIES, suite.REPL_BINARY, *suite.HELLO_FILES, suite.CONFIG,
             'ace_linux_suite.py', 'linux-text.o', 'hello-a2r.elf', 'hello-a2c.elf')
    return inputs.digest([manifest['tests'], manifest['generated'], manifest['tools'],
                          {k: manifest['files'][k] for k in names}])


def tool_identity(manifest):
    tools = manifest['tools']
    require(tools.get('allow_dirty', False) is False, 'dirty preparation')
    linker = checked_digest(tools['elf_linker']['sha256'], 'guest linker')
    equal(manifest['files']['elf-linker'], linker, 'packaged linker')
    locks = tools['provider_locks']
    require(isinstance(locks, dict), 'invalid provider locks')
    for name, digest in locks.items():
        checked_digest(digest, name)
    return linker, locks


def verify_replay(stage, result, receipt, doc, spec):
    """Keep a failed attempt attributable, even when a later attempt passed."""
    require(result['passed'] is False and type(receipt['exit']) is int,
            'only failed attempts can be superseded')
    require(isinstance(result['work_leftovers'], list), 'missing replay cleanup evidence')
    if 'error' in result:
        require(receipt['exit'] == 2 and isinstance(result['error'], str) and result['error'].strip(),
                'invalid infrastructure failure')
        return {'error': result['error']}
    equal(receipt['exit'], 1, 'failed suite exit')
    failures = []
    if stage in ('language', 'stdlib'):
        lang = stage == 'language'
        expected = inputs.batch_rows(doc, receipt['batch']) if lang else stdlib_rows(spec)
        key = LANG_KEY if lang else STD_KEY
        rows = result[stage]['results']
        keys = ordered(rows, key)
        equal(keys, ordered(expected, key), 'first failure keys')
        counts = {'total': len(rows), 'PASS': 0, 'FAIL': 0}
        if lang:
            counts['SKIP'] = 0
        for identity, row, source in zip(keys, rows, expected):
            if source.get('state') == 'SKIP':
                fields(row, {'result': 'SKIP', 'skip': source['skip']})
            else:
                require(row['result'] in ('PASS', 'FAIL'), 'invalid first attempt result')
            counts[row['result']] += 1
            if row['result'] == 'FAIL':
                reason = row.get('mismatches') if lang else row.get('detail')
                require(reason, f'missing first failure reason for {identity}')
                failures.append({'cell': identity, 'reason': reason})
        equal(result[stage]['counts'], counts, 'first failure counts')
    else:
        names = {'hello': ('route', ROUTES), 'repl': ('name', ('state-and-recovery', 'eof')),
                 'tests': ('name', expected_tests())}
        for part in (('repl', 'tests') if stage == 'tests' else (stage,)):
            require(part in names, 'invalid public stage failure')
            field, identities = names[part]
            rows = result[part]
            equal(ordered(rows, (field,)), [(k,) for k in identities], 'first failure keys')
            for row in rows:
                require(row['result'] in ('PASS', 'FAIL'), 'invalid public stage result')
                if row['result'] == 'FAIL':
                    failures.append({'cell': (part, row[field]), 'exit': row['exit']})
    require(failures or result['work_leftovers'], 'no evidence for failed attempt')
    return {'failures': failures}


def common_observations(common, observed):
    """Only borrow a producer's own public results when all common inputs match."""
    effective = dict(observed)
    for (producer, batch), digest in common.items():
        if batch not in (*BATCHES, 'stdlib'):
            continue
        for stage in COMMON:
            key = producer, batch, stage
            if key not in effective:
                require(digest == common[producer, BATCHES[0]],
                        f'{producer}/{batch}: common inputs changed, rerun public stages')
                effective[key] = observed[producer, BATCHES[0], stage]
    return effective


def receipt_identity(root, r, doc, generation, spec_hash, *, full=False):
    producer, batch, stage = r['producer'], r['batch'], r['stage']
    if batch == 'base':
        schema, digest = suite.SCHEMA, doc['input_sha256']
    elif batch == 'stdlib':
        require(spec_hash is not None, '--stdlib is required for /4')
        schema, digest = suite.STDLIB_SCHEMA, spec_hash
    else:
        schema, digest = suite.LANGUAGE_SCHEMA, doc['batches'][batch]['input_sha256']
    fields(r, {'generation': generation, 'input_sha256': digest})
    if 'revision' in r:
        equal(r['revision'], doc['revision'], 'receipt revision')
    mp, rp = child(root, r['manifest']), child(root, r['result'])
    require(mp.name == 'manifest.json' and rp.name == 'result.json', 'unexpected receipt filenames')
    for key in ('manifest_sha256', 'result_sha256'):
        checked_digest(r[key], key)
    manifest = read(mp, r['manifest_sha256'])
    result = read(rp, r['result_sha256'])
    fields(manifest, {'schema': schema, 'target': suite.TARGET, 'profile': 'debug/test',
                      'revision': doc['revision'], 'lock_sha256': doc['lock_sha256'], 'tests': expected_tests()})
    equal(manifest['tools']['host'], {'W': 'x86_64-pc-windows-msvc', 'S': 'aarch64-unknown-linux-gnu'}[producer],
          'preparation host')
    for route in ROUTES:
        equal(manifest['generated'][route]['status'], 'ready', 'Hello preparation')
    if batch == 'stdlib':
        equal(manifest['stdlib']['spec_sha256'], spec_hash, 'stdlib spec digest')
    fields(result, {'revision': doc['revision'], 'target': suite.TARGET,
                    'manifest_sha256': r['manifest_sha256'], 'stage': stage})
    host = result['host']
    fields(host, {'system': 'Linux', 'architecture': 'x86_64'})
    require(host['os_release'] and host['kernel'] and 'microsoft' not in host['kernel'].lower(), 'invalid VM')
    if full or 'generation' in host:
        equal(host.get('generation'), generation, 'actual VM generation')
    if full:
        checked_digest(r.get('streams_sha256'), 'raw streams')
    if 'streams_sha256' in r:
        equal(streams_sha256(rp.parent), r['streams_sha256'], 'raw streams digest')
    return manifest, mp.parent, result, rp.parent


def audit(index, language, stdlib=None, *, single=None, pair=None, index_sha256=None,
          language_sha256=None, stdlib_sha256=None):
    """Check the selected index in isolation. Full mode requires both complete producers."""
    require(not (single and pair), 'choose either single or pair')
    full = not (single or pair)
    if full:
        checked_digest(index_sha256, 'external index')
        checked_digest(language_sha256, 'external language inputs')
        checked_digest(stdlib_sha256, 'external stdlib inputs')
        require(stdlib is not None, '--stdlib is required for a full audit')
    root = Path(index).resolve().parent
    envelope = read(Path(index), index_sha256)
    doc = read(Path(language), language_sha256)
    equal(doc['input_sha256'], inputs.digest({k: v for k, v in doc.items() if k != 'input_sha256'}),
          'frozen input digest')
    equal(doc['schema'], inputs.SCHEMA, 'language inputs schema')
    equal(doc['semantic_sha256'], inputs.SEMANTIC_SHA256, 'frozen corpus')
    equal(envelope['revision'], doc['revision'], 'revision')
    require(re.fullmatch('[0-9a-f]{40}', doc['revision']), 'invalid revision')
    generation = envelope['generation']
    require(isinstance(generation, str) and generation.strip(), 'empty VM generation')
    spec = read(Path(stdlib), stdlib_sha256) if stdlib else None
    spec_hash = suite.sha256(Path(stdlib)) if stdlib else None
    grouped = group_receipts(envelope['receipts'], selection(single, pair), full)
    if full:
        require(PurePosixPath(generation).is_absolute() and '..' not in PurePosixPath(generation).parts,
                'expected resolved VM generation path')
        equal(spec, inputs.build_stdlib_inputs(), 'standard library source baseline')
        equal(doc['lock_sha256'], suite.sha256(inputs.ROOT / 'Cargo.lock'), 'checkout Cargo.lock')
        equal(doc['suite_sha256'], suite.sha256(inputs.ROOT / inputs.SUITE), 'checkout language suite')
    locks, guest_linker = {}, None
    observed, manifests, common, replays = {}, {}, {}, []
    host, seen = None, set()
    for key, rounds in sorted(grouped.items()):
        producer, batch, stage = key
        for n in sorted(rounds):
            r = rounds[n]
            try:
                m, folder, result, outdir = receipt_identity(root, r, doc, generation, spec_hash, full=full)
                require(outdir not in seen, f'duplicate receipt path {outdir}')
                seen.add(outdir)
                if host is None:
                    host = result['host']
                equal(result['host'], host, 'VM identity')
                prior = manifests.setdefault((producer, batch), r['manifest_sha256'])
                equal(r['manifest_sha256'], prior, 'mixed manifests')
                linker, providers = tool_identity(m)
                if guest_linker is None:
                    guest_linker = linker
                equal(linker, guest_linker, 'VM linker SHA-256')
                equal(locks.setdefault(batch, providers), providers, f'{batch} W/S provider locks')
                common[producer, batch] = common_identity(m)
                if n != len(rounds):
                    failure = verify_replay(stage, result, r, doc, spec)
                    replays.append({'key': key, 'first': r['result_sha256'], 'round': n, 'exit': r['exit'],
                                    'reason': rounds[n + 1]['reason'], 'leftovers': result['work_leftovers'],
                                    **failure})
                    continue
                fields(r, {'exit': 0})
                fields(result, {'work_leftovers': []})
                require('error' not in result and not (outdir / 'work').exists(), 'unresolved work or failure')
                if stage in COMMON:
                    obs = public_stage(stage, m, result, outdir)
                else:
                    obs = corpus_stage(stage, batch, doc, spec, m, folder, result, outdir)
                equal(result['passed'], True, 'passed')
                observed[key] = obs
            except ERRORS as e:
                raise ValueError(f'{producer}/{batch}/{stage} round {n}: {e}') from e
    if full:
        cells = [k for b in BATCHES for k in observed['W', b, 'language']]
        require(len(cells) == len(set(cells)) == 2174 and set(cells) == set(ordered(doc['rows'], LANG_KEY)),
                'incomplete or overlapping language corpus')
        language = [obs for b in BATCHES for obs in observed['W', b, 'language'].values()]
        equal(sum(row[0] == 'SKIP' for row in language), 115, 'frozen skip count')
        std = observed['W', 'stdlib', 'stdlib']
        require(len(std) == 17 and len({k[0] for k in std}) == 5, 'incomplete stdlib corpus')
    if not single:
        effective = common_observations(common, observed) if full else observed
        for p, batch, stage in sorted(effective):
            if p == 'W':
                w, s = effective[p, batch, stage], effective['S', batch, stage]
                require(w.keys() == s.keys(), f'{batch}/{stage}: W/S keys')
                for cell in w:
                    equal(s[cell], w[cell], f'{batch}/{stage} W/S {cell}')
    return {'scope': single or pair or 'full', 'revision': doc['revision'], 'generation': generation,
            'index_sha256': index_sha256, 'language_sha256': language_sha256, 'stdlib_sha256': stdlib_sha256,
            'provider_locks': locks, 'elf_linker_sha256': guest_linker,
            'passed': True, 'replays': replays, 'verified': [
                {'producer': p, 'batch': b, 'stage': s, 'count': len(rows),
                 'manifest_sha256': manifests[p, b], 'result_sha256': grouped[p, b, s][len(grouped[p, b, s])]['result_sha256'],
                 'streams_sha256': grouped[p, b, s][len(grouped[p, b, s])].get('streams_sha256'),
                 'observation_sha256': inputs.digest(sorted(rows.items()))}
                for (p, b, s), rows in observed.items()]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--index', required=True, type=Path)
    parser.add_argument('--index-sha256')
    parser.add_argument('--language-sha256', help='external language input file SHA-256')
    parser.add_argument('--stdlib-sha256', help='external SpecDoc file SHA-256')
    parser.add_argument('--language', required=True, type=Path)
    parser.add_argument('--stdlib', type=Path)
    parser.add_argument('--out', type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--single', metavar='PRODUCER/BATCH/STAGE')
    group.add_argument('--pair', metavar='BATCH/STAGE')
    args = parser.parse_args()
    try:
        report = audit(args.index, args.language, args.stdlib, single=args.single,
                       pair=args.pair, index_sha256=args.index_sha256,
                       language_sha256=args.language_sha256, stdlib_sha256=args.stdlib_sha256)
        encoded = json.dumps(report, indent=2, ensure_ascii=False, allow_nan=False) + '\n'
        if args.out:
            with args.out.open('x', encoding='utf-8', newline='\n') as handle:
                handle.write(encoded)
        else:
            print(encoded, end='')
    except ERRORS as error:
        parser.exit(1, f'ace-linux comparison: {error}\n')


if __name__ == '__main__':
    main()
