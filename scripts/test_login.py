#!/usr/bin/env python3
"""Login-shell startup contract in isolated homes; no personal configuration."""
import os
import pty
import select
import signal
import time
from pathlib import Path
import subprocess
import tempfile
import unittest

BIN = os.environ.get('BOSH_BIN', str(Path(__file__).resolve().parents[1] / 'target/debug/bosh'))


class Login(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.home = Path(self.tmp.name)
        self.root = self.home / '.config/bosh'
        self.root.mkdir(parents=True)
        self.env = {'HOME': str(self.home), 'PATH': '/usr/bin:/bin'}
        self.profile('login.bosh', 'ORDER=login; export LOGIN_VALUE=ready')
        self.profile('init.bosh', 'ORDER=${ORDER}:init')

    def tearDown(self):
        self.tmp.cleanup()

    def profile(self, name, code):
        p = self.root / name
        p.write_text('# bosh-plugin v1\n' + code + '\n')
        p.chmod(0o600)
        return p

    def boshrc(self, code):
        p = self.home / '.boshrc'
        p.write_text('# bosh-plugin v1\n' + code + '\n')
        p.chmod(0o600)
        return p

    def run_bosh(self, args, text='', argv0=None):
        return subprocess.run([argv0 or BIN, *args], executable=BIN,
                              input=text, text=True, env=self.env, cwd=self.home,
                              capture_output=True, timeout=5)

    def test_login_command_and_combined_options(self):
        for flags in [['-lc'], ['--login', '-c'], ['-l', '-c']]:
            out = self.run_bosh(flags + ['printf "%s|%s|%s" "$LOGIN_VALUE" "$ORDER" "$1"', 'name', 'two words'])
            self.assertEqual((out.returncode, out.stdout, out.stderr), (0, 'ready|login|two words', ''))

    def test_interactive_login_order(self):
        for flags in [['-li'], ['-il'], ['--login', '-i']]:
            out = self.run_bosh(flags, 'printf "%s" "$ORDER"\nexit\n')
            self.assertEqual((out.returncode, out.stdout, out.stderr), (0, 'login:init', ''))

    def test_interactive_nonlogin_loads_init_once(self):
        self.profile('init.bosh', 'printf initialized; ORDER=init')
        out = self.run_bosh(['-i'], 'printf "%s|%s" "$ORDER" "${LOGIN_VALUE-unset}"\nexit\n')
        self.assertEqual((out.returncode, out.stdout, out.stderr), (0, 'initializedinit|unset', ''))
        out = self.run_bosh(['--noprofile', '-i'], 'printf "%s" "${ORDER-unset}"\nexit\n')
        self.assertEqual((out.returncode, out.stdout), (0, 'unset'))
        custom = self.profile('custom.bosh', 'printf custom')
        out = self.run_bosh(['--init-plugin', str(custom), '-i'], 'exit\n')
        self.assertEqual((out.returncode, out.stdout), (0, 'custom'))
        for args, text in [(['-c', 'true'], ''), ([], 'true\n')]:
            self.assertEqual(self.run_bosh(args, text).stdout, '')

    def test_boshrc_order_and_isolation(self):
        self.boshrc('ORDER=${ORDER}:boshrc')
        for args, expected in [(['-i'], ':init:boshrc'), (['-li'], 'login:init:boshrc')]:
            out = self.run_bosh(args, 'printf "%s" "$ORDER"\nexit\n')
            self.assertEqual((out.returncode, out.stdout, out.stderr), (0, expected, ''))
        for args in [['-c', 'printf "%s" "${ORDER-unset}"'], ['-lc', 'printf "%s" "$ORDER"']]:
            out = self.run_bosh(args)
            self.assertNotIn('boshrc', out.stdout)
        out = self.run_bosh(['--noprofile', '-i'], 'printf "%s" "${ORDER-unset}"\nexit\n')
        self.assertEqual((out.returncode, out.stdout), (0, 'unset'))
        custom = self.profile('custom.bosh', 'ORDER=custom')
        out = self.run_bosh(['--init-plugin', str(custom), '-i'], 'printf "%s" "$ORDER"\nexit\n')
        self.assertEqual((out.returncode, out.stdout), (0, 'custom'))

    def test_boshrc_validation_and_missing_home(self):
        for code, status in [('exit 9', 9), ('return 7', 7)]:
            self.boshrc(code)
            out = self.run_bosh(['-i'], 'echo must-not-run\n')
            self.assertEqual((out.returncode, out.stdout), (status, ''))
        self.boshrc('echo must-not-run').chmod(0o666)
        out = self.run_bosh(['-i'], 'echo must-not-run\n')
        self.assertNotEqual(out.returncode, 0)
        self.assertEqual(out.stdout, '')
        self.boshrc('echo must-not-run').write_text('echo invalid-header\n')
        (self.home / '.boshrc').chmod(0o600)
        out = self.run_bosh(['-i'], 'echo must-not-run\n')
        self.assertNotEqual(out.returncode, 0)
        self.assertEqual(out.stdout, '')
        self.env.pop('HOME')
        out = self.run_bosh(['-i'], 'exit\n')
        self.assertEqual(out.returncode, 0)
        self.env['HOME'] = 'relative'
        self.env['XDG_CONFIG_HOME'] = str(self.home / '.config')
        out = self.run_bosh(['-i'], 'echo must-not-run\n')
        self.assertNotEqual(out.returncode, 0)
        self.assertEqual(out.stdout, '')

    def test_nonlogin_init_validation(self):
        for code, status in [('exit 9', 9), ('return 7', 7)]:
            self.profile('init.bosh', code)
            out = self.run_bosh(['-i'], 'echo must-not-run\n')
            self.assertEqual((out.returncode, out.stdout), (status, ''))
        self.profile('init.bosh', 'echo must-not-run').chmod(0o666)
        out = self.run_bosh(['-i'], 'echo must-not-run\n')
        self.assertNotEqual(out.returncode, 0)
        self.assertEqual(out.stdout, '')
        (self.root / 'init.bosh').unlink()
        self.assertEqual(self.run_bosh(['-i'], 'exit\n').returncode, 0)
        self.env['XDG_CONFIG_HOME'] = 'relative'
        self.assertNotEqual(self.run_bosh(['-i'], 'exit\n').returncode, 0)

    def test_login_argv0_and_name(self):
        out = self.run_bosh(['-i'], 'printf "%s|%s" "$ORDER" "$0"\nexit\n', '-bosh')
        self.assertEqual((out.returncode, out.stdout), (0, 'login:init|-bosh'))
        out = self.run_bosh([], 'printf "%s" "$ORDER"', '-bosh-shell')
        self.assertEqual(out.stdout, 'login')

    def test_nonlogin_ignores_profiles(self):
        for args, text in [(['-c', 'printf "%s" "${LOGIN_VALUE-unset}"'], ''),
                           (['-i'], 'printf "%s" "${LOGIN_VALUE-unset}"\nexit\n')]:
            out = self.run_bosh(args, text)
            self.assertEqual(out.stdout, 'unset')
        (self.home / '.profile').write_text('echo must-not-load\n')
        out = self.run_bosh(['-lc', 'true'])
        self.assertEqual(out.stdout, '')

    def test_rescue_and_explicit_init_override(self):
        self.profile('login.bosh', 'exit 33')
        out = self.run_bosh(['-l', '--noprofile', '-c', 'printf rescue'])
        self.assertEqual((out.returncode, out.stdout), (0, 'rescue'))
        custom = self.profile('custom.bosh', 'ORDER=custom')
        out = self.run_bosh(['-l', '--noprofile', '--init-plugin', str(custom), '-i'], 'printf "%s" "$ORDER"\nexit\n')
        self.assertEqual(out.stdout, 'custom')
        self.profile('login.bosh', 'ORDER=login')
        self.profile('custom.bosh', 'ORDER=${ORDER}:custom')
        out = self.run_bosh(['--init-plugin', str(custom), '-li'], 'printf "%s" "$ORDER"\nexit\n')
        self.assertEqual(out.stdout, 'login:custom')

    def test_startup_failure_and_exit_stop_command(self):
        for code, expected in [('exit 0', 0), ('exit 9', 9), ('return 7', 7), ('false', 1)]:
            self.profile('login.bosh', code)
            out = self.run_bosh(['-lc', 'printf must-not-run'])
            self.assertEqual((out.returncode, out.stdout), (expected, ''))

    def test_bad_permissions_and_missing_files(self):
        (self.root / 'login.bosh').chmod(0o666)
        out = self.run_bosh(['-lc', 'printf must-not-run'])
        self.assertNotEqual(out.returncode, 0)
        self.assertEqual(out.stdout, '')
        (self.root / 'login.bosh').unlink()
        out = self.run_bosh(['-lc', 'printf missing-is-ok'])
        self.assertEqual((out.returncode, out.stdout), (0, 'missing-is-ok'))

    def test_xdg_absolute_and_relative(self):
        self.env['XDG_CONFIG_HOME'] = str(self.home / 'custom config')
        self.root = Path(self.env['XDG_CONFIG_HOME']) / 'bosh'
        self.root.mkdir(parents=True)
        self.profile('login.bosh', 'ORDER=xdg')
        out = self.run_bosh(['-lc', 'printf "%s" "$ORDER"'])
        self.assertEqual(out.stdout, 'xdg')
        self.env['XDG_CONFIG_HOME'] = 'relative'
        self.assertNotEqual(self.run_bosh(['-lc', 'true']).returncode, 0)
        self.assertEqual(self.run_bosh(['-l', '--noprofile', '-c', 'true']).returncode, 0)

    def test_script_separator_and_stdin_arguments(self):
        (self.home / '-script').write_text('printf "%s|%s" "$LOGIN_VALUE" "$1"')
        out = self.run_bosh(['-l', '--', '-script', 'two words'])
        self.assertEqual(out.stdout, 'ready|two words')
        out = self.run_bosh(['-ls', '--', 'two words'], 'printf "%s|%s" "$LOGIN_VALUE" "$1"')
        self.assertEqual(out.stdout, 'ready|two words')

    def test_stdin_preserves_option_like_arguments(self):
        out = self.run_bosh(['-s', '--login', '-anything'], 'printf "%s|%s|%s" "${LOGIN_VALUE-unset}" "$1" "$2"')
        self.assertEqual(out.stdout, 'unset|--login|-anything')

    def test_non_utf8_login_name_is_rejected(self):
        out = self.run_bosh(['-c', 'true'], argv0=b'-bosh-\xff')
        self.assertEqual(out.returncode, 2)
        self.assertIn('non-UTF-8 argument', out.stderr)
        self.assertNotIn('panicked', out.stderr)

    def test_profile_exit_does_not_wait_for_stdin(self):
        self.profile('login.bosh', 'exit 19')
        child = subprocess.Popen([BIN, '-l'], env=self.env, stdin=subprocess.PIPE,
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            self.assertEqual(child.wait(timeout=3), 19)
        finally:
            if child.poll() is None: child.kill()
            child.communicate()

    def check_terminal(self, argv0, expected):
        self.profile('init.bosh', 'ORDER=${ORDER}:init; bosh-prompt format "configured> "')
        pid, fd = pty.fork()
        if pid == 0:
            os.chdir(self.home)
            os.execve(BIN, [argv0], self.env)
        def until(marker):
            data = b''
            deadline = time.monotonic() + 5
            while marker not in data:
                if time.monotonic() > deadline: raise AssertionError((marker, data))
                if select.select([fd], [], [], .1)[0]: data += os.read(fd, 65536)
            return data
        try:
            until(b'configured> ')
            os.write(fd, b'printf "%s|%s\\n" "$ORDER" "$0"\n')
            until(expected)
            os.write(fd, b'exit\n')
            deadline = time.monotonic() + 5
            while True:
                done, status = os.waitpid(pid, os.WNOHANG)
                if done:
                    self.assertEqual(os.waitstatus_to_exitcode(status), 0)
                    break
                if time.monotonic() > deadline: raise AssertionError('login shell did not exit')
                time.sleep(.02)
        finally:
            try: os.kill(pid, signal.SIGKILL)
            except ProcessLookupError: pass
            os.close(fd)

    def test_real_login_terminal(self):
        self.check_terminal('-bosh', b'login:init|-bosh\r\n')

    def test_real_nonlogin_terminal(self):
        self.check_terminal(BIN, b':init|bosh\r\n')

    def test_invalid_options(self):
        for args in [['-lc'], ['-cs', 'true'], ['-sc', 'true'], ['--unknown'], ['--init-plugin']]:
            self.assertNotEqual(self.run_bosh(args).returncode, 0, args)


if __name__ == '__main__':
    unittest.main()
