#!/usr/bin/env python3
"""Credential launch boundaries, using synthetic data only."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

BIN = os.environ.get('BOSH_BIN', str(Path(__file__).resolve().parents[1] / 'target/debug/bosh'))


class Credentials(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.key = self.write('key', 'synthetic-value\n')
        self.profile = self.root / 'profile.json'
        self.config = {'version': 1, 'command': '/bin/sh', 'inherit': [],
                       'env': {'TEST_KEY': {'file': str(self.key), 'format': 'text'}}}
        self.save()

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, name, text):
        p = self.root / name
        p.write_text(text)
        p.chmod(0o600)
        return p

    def save(self):
        self.write('profile.json', json.dumps(self.config))

    def run_shell(self, code):
        return subprocess.run([BIN, '-c', code], cwd=self.root,
                              env={'PATH': '/usr/bin:/bin', 'TEST_KEY': 'parent', 'UNRELATED': 'private'},
                              capture_output=True, timeout=5)

    def launch(self, args=''):
        return self.run_shell(f'bosh-credential run {self.profile} -- {args}')

    def test_function_arguments_and_parent_isolation(self):
        out = self.run_shell(f'''codex() {{ bosh-credential run {self.profile} -- "$@"; }};
            codex -c 'printf "%s|%s|%s" "$TEST_KEY" "$UNRELATED" "$1"' name 'two words';
            printf '|%s' "$TEST_KEY"''')
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(out.stdout, b'synthetic-value||two words|parent')

    def test_literal_data_and_rotation(self):
        for value in ['$(touch marker)', '`touch marker`', 'rotated-value']:
            self.key.write_text(value)
            out = self.launch("-c 'printf %s \"$TEST_KEY\"'")
            self.assertEqual(out.stdout.decode(), value, out.stderr)
            self.assertFalse((self.root / 'marker').exists())

    def test_inspect_does_not_read_source(self):
        self.key.unlink()
        out = self.run_shell(f'bosh-credential inspect {self.profile}')
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertIn(str(self.key).encode(), out.stdout)
        self.assertNotIn(b'synthetic-value', out.stdout + out.stderr)
        self.assertNotEqual(self.launch().returncode, 0)

    def test_unsafe_and_special_sources_fail_closed(self):
        for mode in [0o644, 0o620, 0o602]:
            self.key.chmod(mode)
            out = self.launch("-c 'touch marker'")
            self.assertNotEqual(out.returncode, 0)
            self.assertNotIn(b'synthetic-value', out.stdout + out.stderr)
        self.key.unlink()
        os.mkfifo(self.key)
        self.assertNotEqual(self.launch().returncode, 0)
        self.key.unlink()
        os.symlink('/etc/passwd', self.key)
        self.assertNotEqual(self.launch().returncode, 0)
        self.assertFalse((self.root / 'marker').exists())

    def test_profile_permissions_schema_and_absolute_paths(self):
        self.profile.chmod(0o644)
        self.assertNotEqual(self.launch().returncode, 0)
        for update in [{'unknown': True}, {'version': 2}, {'command': 'sh'}, {'inherit': ['BAD-NAME']}]:
            old = self.config.copy()
            self.config.update(update)
            self.save()
            self.assertNotEqual(self.launch().returncode, 0)
            self.config = old

    def test_json_and_dotenv_selected_values(self):
        for fmt, payload in [('json', '{"chosen":"test-only","other":"hidden"}'),
                             ('dotenv', "# comment\nchosen='test-only'\nother=hidden\n")]:
            self.key.write_text(payload)
            self.config['env']['TEST_KEY'].update(format=fmt, key='chosen')
            self.save()
            out = self.launch("-c 'printf %s \"$TEST_KEY\"'")
            self.assertEqual(out.stdout, b'test-only', out.stderr)
        self.key.write_text('chosen=one\nchosen=two\n')
        self.assertNotEqual(self.launch().returncode, 0)

    def test_missing_invalid_and_oversized_values(self):
        for payload in ['', 'a\x00b', 'x' * 65537]:
            self.key.write_text(payload)
            out = self.launch("-c 'touch marker'")
            self.assertNotEqual(out.returncode, 0)
            self.assertFalse((self.root / 'marker').exists())

    def test_exit_status_inheritance_and_redirection(self):
        self.config['inherit'] = ['UNRELATED']
        self.save()
        out = self.launch("-c 'printf %s \"$UNRELATED\"; exit 23' > result")
        self.assertEqual(out.returncode, 23, out.stderr)
        self.assertEqual((self.root / 'result').read_text(), 'private')

    def test_pipeline_background_and_empty_argument(self):
        out = self.launch("""-c 'printf "%s|%s" "$#" "$1"' name '' | /bin/cat""")
        self.assertEqual(out.stdout, b'1|', out.stderr)
        out = self.run_shell(f"bosh-credential run {self.profile} -- -c 'exit 17' & wait \"$!\"")
        self.assertEqual(out.returncode, 17, out.stderr)

    def test_all_sources_resolve_before_execution(self):
        self.config['env']['OTHER'] = {'file': str(self.root / 'missing'), 'format': 'text'}
        self.save()
        out = self.launch("-c 'touch marker'")
        self.assertNotEqual(out.returncode, 0)
        self.assertNotIn(b'synthetic-value', out.stdout + out.stderr)
        self.assertFalse((self.root / 'marker').exists())

    def test_malformed_selected_json_and_dotenv(self):
        for fmt, payload in [('json', '{malformed-private'), ('json', '{"chosen":22}'),
                             ('json', '{"other":"private"}'), ('dotenv', "chosen='private"),
                             ('dotenv', 'export chosen=private')]:
            self.config['env']['TEST_KEY'].update(format=fmt, key='chosen')
            self.save()
            self.key.write_text(payload)
            out = self.launch()
            self.assertNotEqual(out.returncode, 0)
            self.assertNotIn(b'private', out.stdout + out.stderr)

    def test_absolute_target_ignores_path_replacement(self):
        fake = self.write('sh', '#!/bin/sh\ntouch marker\n')
        fake.chmod(0o700)
        self.config['inherit'] = ['PATH']
        self.save()
        out = self.run_shell(f"PATH={self.root}; bosh-credential run {self.profile} -- -c 'printf trusted'")
        self.assertEqual(out.stdout, b'trusted', out.stderr)
        self.assertFalse((self.root / 'marker').exists())

    def test_provider_inspection_and_inherited_references(self):
        self.config.update(provider='onepassword', op=str(self.root / 'missing-op'),
                           inherit=['UNRELATED'], env={'TEST_KEY': {'op': 'op://vault/item/key'}})
        self.save()
        out = self.run_shell(f'bosh-credential inspect {self.profile}')
        self.assertEqual(out.returncode, 0, out.stderr)
        out = self.run_shell(f"UNRELATED=op://unlisted/item/key; bosh-credential run {self.profile} --")
        self.assertNotEqual(out.returncode, 0)
        self.assertIn(b'inherited 1Password references', out.stderr)
        self.config['env']['TEST_KEY']['op'] = 'op://$VAULT/item/key'
        self.save()
        self.assertNotEqual(self.launch().returncode, 0)

    def test_onepassword_delegation_and_failure(self):
        op = self.write('op', '#!/bin/sh\n[ "$1" = run ] && [ "$2" = -- ] || exit 90\nshift 2\n[ "$TEST_KEY" = op://vault/item/key ] || exit 91\nexport TEST_KEY=resolved-test\nexec "$@"\n')
        op.chmod(0o700)
        self.config.update(provider='onepassword', op=str(op),
                           env={'TEST_KEY': {'op': 'op://vault/item/key'}})
        self.save()
        out = self.launch("-c 'printf %s \"$TEST_KEY\"'")
        self.assertEqual(out.stdout, b'resolved-test', out.stderr)
        op.write_text('#!/bin/sh\nexit 42\n')
        self.assertEqual(self.launch("-c 'touch marker'").returncode, 42)
        self.assertFalse((self.root / 'marker').exists())


if __name__ == '__main__':
    unittest.main()
