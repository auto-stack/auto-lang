"""Adversarial admission controls for the public fixed four-owner gate."""
import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent / 'test-governance'))
import four_repository as gate


class FourOwnerControls(unittest.TestCase):
    def test_core_install_requires_current_owner_host(self):
        lang, ui, man = (Path(name) for name in ("lang", "ui", "man"))
        legs = [{"leg": "man-tcore", "cwd": man}]
        with patch.object(gate.full.os, "environ", {"AUTO_INSTALL_FAKE_HOST": "stale"}):
            env = gate.full.child_env(lang, ui, man)
        host = Path(env["AUTO_INSTALL_FAKE_HOST"])
        self.assertEqual(host.parent, man / "target/debug")
        self.assertEqual(host.stem, "fake-host")
        with patch.object(gate.full, "command", side_effect=[0, 0]) as command:
            gate.full.man_bootstrap(legs, lang, ui, Path("out"), 10, env)
            self.assertEqual(command.call_args.args[1], man)
            self.assertEqual(command.call_args.args[0], [
                "cargo", "build", "--locked", "-p", "auto-man-install", "--bin", "fake-host"])
        with patch.object(gate.full, "command", side_effect=[0, 1]):
            with self.assertRaisesRegex(ValueError, "fake-host"):
                gate.full.man_bootstrap(legs, lang, ui, Path("out"), 10, env)

    def test_distribution_consumer_source_and_closure_controls(self):
        # Run the existing real distribution-consumer oracle, including its
        # current-cohort source/closure mutations, without legacy tm fixtures.
        suite = gate.module('four_distribution_controls', Path(__file__).parent / 'tests/test_web_test_ownership.py')
        suite.WebOwnershipTests('test_distribution_rejects_partial_missing_steps_changed_sources_and_unexecuted_commands').debug()

    def test_web_original_required_cannot_be_consistently_dropped(self):
        from test_identity_migrations import web_coverage
        coverage = web_coverage(gate.ROOT)
        selected = set(coverage['required'])
        ids = selected | set(coverage['ignored'])
        self.assertEqual((len(ids), len(selected)), (194, 192))
        gate.owner_selection('web', ids, selected)
        for name in selected:
            with self.assertRaisesRegex(ValueError, 'migrated required'):
                gate.owner_selection('web', ids | {'replacement'}, selected - {name} | {'replacement'})
        with self.assertRaisesRegex(ValueError, 'migrated required'):
            gate.owner_selection('web', ids | set(coverage['retirement']['ids']), selected)

    def test_combined_migration_requires_all_current_passes(self):
        from test_identity_migrations import validate_historical_obligations, web_coverage
        coverage = web_coverage(gate.ROOT)
        passed = set(coverage['combined'].values())
        self.assertEqual(len(passed), 28)
        ids = coverage['required'] + coverage['ignored']
        catalog = {'obligations': [{'id': leg + '|' + name.replace('\t', '|')}
                                   for leg in ('web-unit', 'web-http', 'web-generation') for name in ids]}
        validate_historical_obligations(catalog, gate.ROOT, combined_passed=passed)
        passed.pop()
        with self.assertRaisesRegex(ValueError, 'combined Web consumer'):
            validate_historical_obligations(catalog, gate.ROOT, combined_passed=passed)

    def test_ui_required_and_actual_media_credit_are_both_required(self):
        baseline, required = gate.full.owner_baseline('ui-full')
        rows = gate.load(gate.ROOT / 'scripts/test-governance/media-test-migrations.json')['migrations']
        moved = {r['old'] for r in rows}
        credit = {r['new'] for r in rows if r['old'] in gate.full.ui_original_baseline()[1]}
        ids, selected = baseline - moved, required - moved
        extra = {'current\textra' + str(i) for i in range(100)}
        ids, selected = ids | extra, selected | extra
        gate.owner_selection('ui-full', ids, selected, credit)
        with self.assertRaisesRegex(ValueError, 'actual media PASS'):
            gate.owner_selection('ui-full', ids, selected, set())
        gate.owner_selection('ui-full', ids - {'current\textra0'}, selected - {'current\textra0'}, credit)
        victim = sorted(required - moved)[0]
        with self.assertRaisesRegex(ValueError, 'baseline coverage lost'):
            gate.owner_selection('ui-full', ids - {victim}, selected - {victim}, credit)

    def test_ui_retirements_are_disjoint_and_cannot_replace_live_tests(self):
        snapshot = gate.load(gate.full.UI_COVERAGE)
        original = gate.load(gate.full.DATA)['ui_original']
        listed, active = gate.full.owner_baseline('ui-full')
        retired = {test for row in snapshot['retired'] for test in row['ids']}
        self.assertEqual((len(listed), len(active), len(retired)), (2378, 2373, 1133))
        self.assertEqual(len(retired - set(original['required_active'])), 14)
        self.assertEqual(gate.full.minimums()['ui-full']['minimum'], len(active) + 10)
        gate.owner_selection('ui-full', listed, active)
        victim = min(active - set(original['required_active']))
        with self.assertRaisesRegex(ValueError, 'baseline coverage lost'):
            gate.owner_selection('ui-full', listed | retired, (active - {victim}) | retired)
        with self.assertRaisesRegex(ValueError, 'baseline coverage lost'):
            gate.owner_selection('ui-full', active, active)
        changed = copy.deepcopy(snapshot)
        changed['retired'][0]['ids'].pop()
        with self.assertRaisesRegex(ValueError, 'partition'):
            gate.full.reconcile_ui_baseline(changed, original)
        changed = copy.deepcopy(snapshot)
        changed['ignored'].append(min(active & set(original['required_active'])))
        with self.assertRaisesRegex(ValueError, 'suppressed'):
            gate.full.reconcile_ui_baseline(changed, original)
        with patch.object(gate.full, 'UI_COVERAGE_SHA256', '0' * 64):
            with self.assertRaisesRegex(ValueError, 'snapshot'):
                gate.full.owner_baseline('ui-full')

    def test_osconfig_requires_real_inputs_and_binds_the_selected_tool(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            env = {'AUTOOS_CONFIG_APP_ROOT': td, 'AUTO_UI_TOOL_BIN': str(root / 'tool')}
            with self.assertRaisesRegex(ValueError, 'AUTOOS_CONFIG_APP_ROOT'):
                gate.osconfig_inputs(root, env)
            bins = root / 'auto-os-config-back/target/debug'
            bins.mkdir(parents=True)
            front = root / 'auto/src/front'
            front.mkdir(parents=True)
            for name in ('auto-os-config-back-server', 'auto-os-config-back-server.exe',
                         'auto_os_config_back.dll', 'libauto_os_config_back.so', 'libauto_os_config_back.dylib'):
                (bins / name).write_bytes(b'fixture')
            for name in ('tool', 'auto/pac.at', 'auto/src/front/app.at', 'auto/src/front/sidebar.at'):
                (root / name).write_bytes(b'fixture')
            first = gate.osconfig_inputs(root, env)
            (front / 'sidebar.at').write_bytes(b'changed')
            second = gate.osconfig_inputs(root, env)
            self.assertNotEqual(first['files'], second['files'])
            (root / 'tool').write_bytes(b'changed')
            self.assertNotEqual(second['tool'], gate.osconfig_inputs(root, env)['tool'])

    def test_osconfig_relink_is_limited_to_discovery_at_the_same_path(self):
        initial = {'root': 'app', 'files': ['app', 'daemon', 'provider'],
                   'tool': {'path': 'bin/tool', 'sha256': 'before'}}
        rebuilt = {**initial, 'tool': {'path': 'bin/tool', 'sha256': 'rebuilt'}}
        bound = gate.bind_osconfig_tool(initial, rebuilt, discovery=True)
        self.assertEqual(bound, rebuilt)
        self.assertNotEqual(initial, bound)
        gate.bind_osconfig_tool(bound, rebuilt)
        with self.assertRaisesRegex(ValueError, 'changed'):
            gate.bind_osconfig_tool(bound, initial)
        for drift in ({**rebuilt, 'files': ['changed']}, {**rebuilt, 'root': 'other'},
                      {**rebuilt, 'tool': {'path': 'another/tool', 'sha256': 'rebuilt'}}):
            with self.assertRaisesRegex(ValueError, 'changed'):
                gate.bind_osconfig_tool(initial, drift, discovery=True)

    def test_man_floor_is_shared_with_receipt_consumer(self):
        with self.assertRaisesRegex(ValueError, 'minimum'):
            gate.owner_selection('man-t', {'p\tt'}, {'p\tt'})

    def test_libtest_summary_cannot_hide_failure_duplicate_or_extra(self):
        raw = b'test a ... ok\ntest result: ok. 1 passed; 0 failed;\n'
        self.assertEqual(gate.libtest_passes(raw, 'p'), {'p\ta'})
        for bad in (raw + b'test a ... ok\n', raw.replace(b'0 failed', b'1 failed'), raw.replace(b'1 passed', b'2 passed')):
            with self.assertRaises(ValueError):
                gate.libtest_passes(bad, 'p')

    def test_public_validator_rejects_missing_leg_and_wrong_checkout(self):
        identities = {k: {'root': str(gate.ROOT if k == 'language' else gate.ROOT.parent / ('auto-' + k))}
                      for k in gate.OWNERS}
        receipt = {'schema': 'four-repository-fixed/1', 'outcome': 'pass',
                   'identities': identities, 'identities_after': identities,
                   'language_groups': gate.LANGUAGE_GROUPS, 'language': {'path': 'mock'}, 'results': []}
        with tempfile.TemporaryDirectory() as td, patch.object(gate, 'snapshot', side_effect=lambda p: {'root': str(p)}), \
                patch.object(gate, 'read', return_value=b''), patch.object(gate, 'fixed_proof', return_value=set()), \
                patch.object(gate, 'require_clean'), patch.object(gate, 'validate_layout'):
            with self.assertRaisesRegex(ValueError, 'external owner leg'):
                gate.validate(receipt, Path(td))
            bad = copy.deepcopy(receipt)
            bad['language_groups'] = gate.LANGUAGE_GROUPS[:-1]
            with self.assertRaisesRegex(ValueError, 'groups omitted'):
                gate.validate(bad, Path(td))

    def test_native_admission_rejects_self_consistent_listing_omission(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            spec = {'leg': 'web', 'cwd': root, 'kind': 'nextest', 'options': ['-p', 'p', '--lib']}
            def listing(names):
                return json.dumps({'rust-suites': {'p': {'package-name': 'p', 'binary-name': 'p', 'cwd': str(root),
                    'testcases': {n: {'ignored': False, 'filter-match': {'status': 'matches'}} for n in names}}}}).encode()
            stored = root / 'list.json'; stored.write_bytes(listing(['a']))
            run = root / 'run.json'; run.write_bytes(b'{"type":"suite","event":"started"}\n'
                b'{"type":"test","event":"started","name":"p::p$a"}\n'
                b'{"type":"test","event":"ok","name":"p::p$a"}\n{"type":"suite","event":"ok"}\n')
            lc, rc = gate.native_commands(spec)
            command = lambda argv: {'argv': argv, 'cwd': str(root), 'exit': 0, 'meter': {'error': None}}
            row = {'listing': gate.proof(stored), 'run_output': gate.proof(run), 'list_command': lc, 'run_command': rc,
                   'cwd': str(root), 'selected_ids': ['p\ta'], 'condition_excluded': [], 'run_exit': 0,
                   'preparation': command(lc), 'execution': command(rc)}
            with patch.object(gate, 'source_listing', return_value=listing(['a'])):
                self.assertEqual(gate.native_proof(row, spec, {}, root / 'check'), ({'p\ta'}, {'p\ta'}))
            with patch.object(gate, 'source_listing', return_value=listing(['a', 'required'])):
                with self.assertRaisesRegex(ValueError, 'denominator'):
                    gate.native_proof(row, spec, {}, root / 'check')
            row['execution']['meter']['error'] = 'descendant leak'
            with self.assertRaisesRegex(ValueError, 'process tree'):
                gate.native_proof(row, spec, {}, root / 'check')

    def test_combined_web_requires_real_passes_and_unchanged_invocation(self):
        spec = gate.combined_web_spec(gate.ROOT)
        self.assertEqual(spec['cwd'], gate.ROOT / 'test/fixtures/modularity/lang-web-e2e')
        for command in gate.native_commands(spec):
            for flag in ('--locked', '--offline', '--config-file'):
                self.assertIn(flag, command)
        ok = b'   Summary [  1.023s] 2 tests run: 2 passed (1 slow), 1 skipped\n'
        gate.verify_combined_summary(ok, 2)
        for bad, count in ((ok, 1), (ok + ok, 2), (ok.replace(b'2 passed', b'1 passed, 1 failed'), 2),
                           (b'Summary [ 0s] 0 tests run: 0 passed\n', 0), (b'', 2)):
            with self.assertRaises(ValueError):
                gate.verify_combined_summary(bad, count)

    def test_output_path_cannot_escape_invocation(self):
        with tempfile.TemporaryDirectory() as td:
            with self.assertRaisesRegex(ValueError, 'escapes'):
                gate.local_output(Path(td), '../another.stdout')

    def test_bare_ok_terminal_cannot_certify_execution(self):
        with self.assertRaisesRegex(ValueError, 'without actual start'):
            gate.native_terminals(b'{"type":"test","event":"ok","name":"p::p$a"}\n', {'p::p$a': {}}, set())

    def test_only_source_pinned_reaped_preparation_auxiliary_is_admitted(self):
        import hashlib
        import process_capture
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            auxiliary = root / 'auxiliary.exe'; auxiliary.write_bytes(b'known compiler helper')
            policy = root / 'policy.json'
            policy.write_text(json.dumps({'schema': 'test-compiler-auxiliaries/1', 'images': [
                {'path': str(auxiliary), 'sha256': hashlib.sha256(auxiliary.read_bytes()).hexdigest()}]}))
            meter = {'exit': 0, 'error': 'descendants live after workload exit',
                     'live_after_exit': {'cleanup_complete': True, 'active': 1, 'remaining_active': 0,
                                        'processes': [{'image': str(auxiliary)}]}}
            record = {'argv': ['cargo', 'nextest', 'list'], 'cwd': str(root), 'exit': 0, 'meter': meter}
            with patch.object(process_capture, 'COMPILER_AUXILIARIES', policy):
                gate.command_proof(record, record['argv'], root, preparation=True)
                with self.assertRaises(ValueError): gate.command_proof(record, record['argv'], root)
                meter['live_after_exit']['remaining_active'] = 1
                with self.assertRaises(ValueError): gate.command_proof(record, record['argv'], root, preparation=True)
                meter['live_after_exit']['remaining_active'] = 0
                meter['accepted_compiler_auxiliary_cleanup'] = True
                auxiliary.write_bytes(b'changed helper')
                with self.assertRaises(ValueError): gate.command_proof(record, record['argv'], root, preparation=True)

    def test_frozen_sources_reject_new_untracked_runtime(self):
        with patch.object(gate.full, 'require_clean_tree'), \
                patch.object(gate.subprocess, 'check_output', side_effect=['', 'scripts/new_runtime.py\n']):
            with self.assertRaisesRegex(ValueError, 'untracked WIP'):
                gate.require_clean('language', gate.ROOT)

    def test_real_schema_source_drift_is_rejected_while_plan_outputs_are_allowed(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            def git(*args):
                gate.subprocess.run(['git', '-C', str(root), *args], check=True, capture_output=True)
            git('init', '--quiet')
            schema = root / 'docs/schema/aura.at'; schema.parent.mkdir(parents=True)
            schema.write_text('fn first() int { 1 }\n')
            report = root / 'docs/plans/report.json'; report.parent.mkdir(parents=True)
            report.write_text('{}')
            git('add', '.')
            git('-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.invalid', 'commit', '-qm', 'fixture')
            before = gate.snapshot(root)
            report.write_text('{"execution":"new output"}')
            gate.require_clean('fixture', root)
            self.assertEqual(before['source_sha256'], gate.snapshot(root)['source_sha256'])
            schema.write_text('fn changed() int { 2 }\n')
            self.assertNotEqual(before['source_sha256'], gate.snapshot(root)['source_sha256'])
            with self.assertRaisesRegex(ValueError, 'source contains'):
                gate.require_clean('fixture', root)
            schema.write_text('fn first() int { 1 }\n')
            (schema.parent/'new-runtime.at').write_text('fn hidden() int { 3 }\n')
            with self.assertRaisesRegex(ValueError, 'source contains'):
                gate.require_clean('fixture', root)

    def test_actual_path_dependency_rejects_another_clean_owner(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            documents = [
                {'packages': [{'name': 'lang', 'manifest_path': str(root/'lang/Cargo.toml'),
                    'dependencies': [{'name': 'web', 'path': str(root/'ambient-web')}]}]},
                {'packages': [{'name': 'web', 'manifest_path': str(root/'selected-web/Cargo.toml'), 'dependencies': []}]}]
            with patch.object(gate.subprocess, 'check_output', side_effect=[json.dumps(d) for d in documents]):
                with self.assertRaisesRegex(ValueError, 'owner mismatch'):
                    gate.validate_layout({'language': root/'lang', 'web': root/'selected-web'})


if __name__ == '__main__':
    unittest.main()
