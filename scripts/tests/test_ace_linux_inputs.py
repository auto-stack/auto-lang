"""Pure selector and input identity controls. No Cargo build or target execution."""
import copy
import hashlib
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_linux_inputs as inputs


def source(path, text):
    data = text.encode('utf-8')
    return {'virtual_path': path, 'text': text, 'bytes': len(data),
            'sha256': hashlib.sha256(data).hexdigest()}


def declaration():
    return {
        'semantic': {
            'case': {'id': 'two-files', 'source': source('main.at', 'use lib.answer\n'),
                     'files': [source('lib.at', 'pub fn answer() int { return 42 }\n')]},
            'options': {'probe_recipe': 'ac/mir-native-language-v1',
                        'probe_bindings': {'native': {'entry': 'd_main', 'caps': []}}},
            'check': {'id': 'ac-direct', 'skip': None},
            'expect': {'exit': 42},
        },
        'origin': {'source_sha256': 'a' * 64, 'oracle_sha256': 'b' * 64},
    }


def project(raw):
    return inputs._language_row(raw, '11_modules', inputs.ROOT)


class LanguageInputs(unittest.TestCase):
    def test_untrusted_grid_rejects_four_single_mutations_and_oracle_drift(self):
        raw = declaration()
        raw['semantic']['check']['skip'] = {'issue': 'gap', 'owner': 'owner', 'reason': 'unsupported'}
        raw['semantic']['case']['id'] = 'known-gap'
        expected = [project(declaration()), project(raw)]
        self.assertEqual(expected[1]['state'], 'SKIP')
        self.assertNotIn('project', expected[1])
        actual = [dict(row, prepared={'status': 'unused'}) for row in copy.deepcopy(expected)]
        inputs.compare_rows(expected, actual)
        with self.assertRaisesRegex(ValueError, 'missing=.*known-gap'):
            inputs.compare_rows(expected, actual[:1])
        with self.assertRaisesRegex(ValueError, 'duplicate.*two-files'):
            inputs.compare_rows(expected, actual + actual[:1])
        with self.assertRaisesRegex(ValueError, 'missing=.*known-gap.*extra=.*unknown'):
            inputs.compare_rows(expected, [actual[0], dict(actual[1], case='unknown')])
        changed = copy.deepcopy(actual)
        changed[1]['skip']['reason'] = 'different'
        with self.assertRaisesRegex(ValueError, 'known-gap.*skip'):
            inputs.compare_rows(expected, changed)
        changed = copy.deepcopy(actual)
        changed[0]['expect']['exit'] = 41
        with self.assertRaisesRegex(ValueError, 'two-files.*expect'):
            inputs.compare_rows(expected, changed)
        inputs.compare_rows(expected, actual)

    def test_source_and_project_integrity(self):
        raw = declaration()
        original = project(raw)
        self.assertEqual(original['project']['files'][0]['path'], 'lib.at')
        for where, value in [('text', 'different'), ('virtual_path', '../escape.at'),
                             ('virtual_path', 'main.at'), ('bytes', 0)]:
            with self.subTest(where=where, value=value):
                changed = copy.deepcopy(raw)
                changed['semantic']['case']['files'][0][where] = value
                with self.assertRaises(ValueError):
                    project(changed)
        raw['semantic']['case']['files'] = [source('lib.at', 'replace and rehash\n')]
        with self.assertRaisesRegex(ValueError, 'project'):
            inputs.compare_rows([original], [project(raw)])

    def test_bad_binding_and_incomplete_skip(self):
        raw = declaration()
        raw['semantic']['check']['skip'] = {'issue': 'gap', 'owner': 'owner'}
        with self.assertRaisesRegex(ValueError, 'SKIP'):
            project(raw)
        raw['semantic']['check']['id'] = 'av'
        with self.assertRaisesRegex(ValueError, 'recipe'):
            project(raw)

    def test_equivalent_slices_exhaust_generics_without_module_selection(self):
        sources = {}
        for stem, n in zip(inputs.GENERIC_FILES, (16, 24, 63, 17), strict=True):
            for i in range(n):
                sources[f'{stem}.{i:02d}'] = {'module': '15_generics', 'file': f'15_generics/{stem}.case.ad'}
        batches = list(inputs._selectors(sources))
        self.assertEqual([b[0] for b in batches], ['pilot'] + [f'lang-{i:02d}' for i in range(1, 13)])
        selected = set()
        for name, selector, args in batches[1:]:
            if name in ('lang-08', 'lang-10', 'lang-11'):
                self.assertEqual(selector, '--language-cases')
                self.assertEqual(len(args), 40)
                self.assertFalse(selected.intersection(args))
                selected.update(args)
            else:
                self.assertEqual(selector, '--language-modules')
                self.assertNotIn('15_generics', args)
        self.assertEqual(selected, set(sources))
        del sources['list-methods.00']
        with self.assertRaisesRegex(ValueError, '15_generics'):
            list(inputs._selectors(sources))

    def test_frozen_batch_guards_selector_order_and_identity(self):
        row = project(declaration())
        peer = dict(row, case='second')
        doc = {'schema': inputs.SCHEMA, 'revision': 'a' * 40, 'suite_sha256': 'b' * 64,
               'lock_sha256': 'c' * 64, 'rows': [row, peer]}
        meta = {'selector': '--language-cases', 'args': ['second', 'two-files'],
                'keys': [[r['module'], r['case'], r['check']] for r in doc['rows']]}
        meta['input_sha256'] = inputs._batch_digest(doc, 'pilot', meta, doc['rows'])
        doc['batches'] = {'pilot': meta}
        self.assertEqual(inputs.batch_rows(doc, 'pilot'), [row, peer])
        for args in ([], ['second', 'second'], ['second', 'unknown'], ['second']):
            invalid = copy.deepcopy(doc)
            invalid['batches']['pilot']['args'] = args
            with self.assertRaises(ValueError):
                inputs.batch_rows(invalid, 'pilot')
        for field, value in [('rows', [peer, row]), ('revision', 'b' * 40), ('lock_sha256', 'd' * 64)]:
            with self.assertRaisesRegex(ValueError, 'digest'):
                inputs.batch_rows(dict(doc, **{field: value}), 'pilot')


if __name__ == '__main__':
    unittest.main()
