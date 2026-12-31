#!/usr/bin/env python3
"""Bounded behavioral checks against explicit expectations and Bash POSIX mode."""
import json
import os
from pathlib import Path
import resource
import platform
import signal
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
BOSH = Path(os.environ.get('BOSH_BIN', ROOT / 'target/debug/bosh')).resolve()
CASES = json.loads((ROOT / 'tests/fixtures/core-cases.json').read_text())
if not CASES or len({case['name'] for case in CASES}) != len(CASES):
    raise ValueError('core cases must be nonempty and have unique names')


def limit_output():
    resource.setrlimit(resource.RLIMIT_FSIZE, (1024 * 1024, 1024 * 1024))


def kill_session(session):
    # bosh deliberately puts pipelines/background jobs in their own process groups.
    if platform.system() == 'Darwin':
        rows = subprocess.check_output(['ps', '-axo', 'pid=,ppid='], text=True, timeout=5)
        pairs = [tuple(map(int, row.split())) for row in rows.splitlines()]
        descendants = {session}
        while True:
            found = {pid for pid, parent in pairs if parent in descendants}
            if found <= descendants:
                break
            descendants |= found
        for pid in descendants:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        return
    for entry in Path('/proc').glob('[0-9]*'):
        try:
            pid = int(entry.name)
            if os.getsid(pid) == session:
                os.kill(pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass


BASH_VERSION = tuple(map(int, subprocess.check_output(
    ['bash', '--noprofile', '--norc', '-c', 'printf "%s %s" "${BASH_VERSINFO[0]}" "${BASH_VERSINFO[1]}"'],
    env={'PATH': '/usr/bin:/bin'}, text=True, timeout=5).split()))


class CoreBehavior(unittest.TestCase):
    def check_case(self, case, executable):
        with tempfile.TemporaryDirectory(prefix='bosh-core-') as directory:
            root = Path(directory)
            for name, contents in case.get('files', {}).items():
                (root / name).write_text(contents)
            with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
                child = subprocess.Popen(executable + ['-c', case['code']], cwd=root,
                                         env={'HOME': str(root), 'PATH': '/usr/bin:/bin', 'LC_ALL': 'C'},
                                         stdin=subprocess.DEVNULL, stdout=stdout, stderr=stderr,
                                         start_new_session=True, preexec_fn=limit_output)
                try:
                    status = child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    self.fail('shell or child process did not finish within 5 seconds')
                finally:
                    kill_session(child.pid)
                    child.wait(timeout=5)
                stdout.seek(0)
                stderr.seek(0)
                actual_out = stdout.read().decode()
                actual_err = stderr.read().decode()
            expected_status = case.get('status', 0)
            if expected_status == 'nonzero':
                self.assertNotEqual(status, 0)
            else:
                self.assertEqual(status, expected_status, actual_err)
            self.assertEqual(actual_out, case['stdout'])
            if case.get('stderr') == 'nonempty':
                self.assertTrue(actual_err)
            else:
                self.assertEqual(actual_err, case.get('stderr', ''))
            for name, contents in case.get('artifacts', {}).items():
                self.assertEqual((root / name).read_text(), contents, name)
            for name in case.get('absent', []):
                self.assertFalse((root / name).exists(), name)


for case in CASES:
    if 'platforms' in case and platform.system() not in case['platforms']:
        continue
    def test(self, case=case):
        for executable in [['bash', '--noprofile', '--norc', '--posix'], [str(BOSH)]]:
            with self.subTest(shell=executable[0]):
                minimum = tuple(case.get('bash_min_version', (0, 0)))
                if executable[0] == 'bash' and BASH_VERSION < minimum:
                    self.skipTest(f'reference Bash {minimum} required; bosh is still checked')
                self.check_case(case, executable)
    setattr(CoreBehavior, 'test_' + case['name'], test)

if __name__ == '__main__':
    unittest.main()
