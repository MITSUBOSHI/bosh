#!/usr/bin/env python3
"""Exercise shell trust boundaries in disposable homes with bounded child lifetimes."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
BOSH = Path(os.environ.get('BOSH_BIN', ROOT / 'target/debug/bosh')).resolve()


class SecurityBoundaries(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix='bosh-security-')
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.env = {'HOME': str(self.root), 'PATH': '/usr/bin:/bin', 'LC_ALL': 'C'}

    def run_shell(self, code):
        return subprocess.run([str(BOSH), '-c', code], cwd=self.root, env=self.env,
                              capture_output=True, text=True, timeout=3)

    def test_inherited_values_and_startup_paths_are_not_executed(self):
        startup = self.root / 'startup'
        startup.write_text('echo wrong > started\n')
        self.env.update({'BASH_ENV': str(startup), 'ENV': str(startup),
                         'BASH_FUNC_injected%%': '() { echo wrong; }',
                         'PAYLOAD': '$(echo wrong > expanded)'})
        result = self.run_shell('printf "%s" "$PAYLOAD"')
        self.assertEqual((result.returncode, result.stdout, result.stderr),
                         (0, self.env['PAYLOAD'], ''))
        self.assertFalse((self.root / 'started').exists())
        self.assertFalse((self.root / 'expanded').exists())

    def test_writable_plugins_are_rejected_before_execution(self):
        plugin = self.root / 'plugin'
        plugin.write_text('# bosh-plugin v1\necho wrong > executed\n')
        for mode in (0o666, 0o664):
            with self.subTest(mode=oct(mode)):
                plugin.chmod(mode)
                result = self.run_shell('bosh-plugin load ./plugin')
                self.assertNotEqual(result.returncode, 0)
                self.assertFalse((self.root / 'executed').exists())
                self.assertIn('permissions', result.stderr)
        plugin.chmod(0o600)
        result = self.run_shell('bosh-plugin load ./plugin')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((self.root / 'executed').exists())

    def test_parameter_errors_do_not_echo_untrusted_values(self):
        result = self.run_shell('unset absent; echo "${absent?\x1b]52;c;fake\x07\u202espoof}"')
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn('\x1b', result.stderr)
        self.assertNotIn('\x07', result.stderr)
        self.assertNotIn('\u202e', result.stderr)
        self.assertIn('required parameter', result.stderr)

    def test_observed_fifo_is_rejected_without_waiting(self):
        fifo = self.root / 'observed'
        os.mkfifo(fifo, 0o600)
        helper = self.root / 'direnv'
        payload = json.dumps({'DIRENV_FILE': str(fifo)})
        helper.write_text("#!/bin/sh\nprintf '%s' '" + payload + "'\n")
        helper.chmod(0o700)
        self.env['PATH'] = str(self.root) + ':/usr/bin:/bin'
        result = self.run_shell('bosh-env sync-direnv && bosh-env show-file 1')
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('regular file', result.stderr)
        self.assertEqual(result.stdout, '')


if __name__ == '__main__':
    unittest.main()
