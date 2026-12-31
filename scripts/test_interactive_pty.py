#!/usr/bin/env python3
"""Exercise native widgets, history sharing and prompt themes through real PTYs."""
import json
import os
import platform
from pathlib import Path
import pty
import select
import signal
import subprocess
import tempfile
import time

BINARY = str(Path(os.environ.get('BOSH_BIN', Path(__file__).resolve().parents[1] / 'target/debug/bosh')).resolve())


class Session:
    def __init__(self, home, plugin, cwd=None, extra=None):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.chdir(cwd or home)
            env = {'HOME': str(home), 'PATH': '/usr/bin:/bin', 'TERM': 'xterm',
                   'USER': 'tester', 'LC_ALL': 'en_US.UTF-8' if platform.system() == 'Darwin' else 'C.UTF-8'}
            env.update(extra or {})
            os.execve(BINARY, [BINARY, '--init-plugin', str(plugin), '-i'], env)

    def send(self, text):
        os.write(self.fd, text.encode() if isinstance(text, str) else text)

    def read(self, expected=b'bosh$ ', timeout=5):
        data = b''
        end = time.monotonic() + timeout
        while expected not in data:
            if time.monotonic() > end:
                raise AssertionError((expected, data))
            if select.select([self.fd], [], [], .02)[0]:
                data += os.read(self.fd, 65536)
        return data

    def close(self):
        try:
            os.kill(self.pid, signal.SIGKILL)
            os.waitpid(self.pid, 0)
        except ProcessLookupError:
            pass
        os.close(self.fd)


def wait_file(path, expected):
    end = time.monotonic() + 5
    while time.monotonic() < end:
        if path.exists() and path.read_text() == expected:
            return
        time.sleep(.01)
    raise AssertionError((path, path.read_text() if path.exists() else 'missing'))


with tempfile.TemporaryDirectory(prefix='bosh-interactive-') as directory:
    home = Path(directory)
    plugin = home / 'init.bosh'
    store = home / 'private/history'
    marker = home / 'widget-result'
    unwanted = home / 'must-not-execute'
    listing = home / 'listing'
    plugin.write_text(f'''# bosh-plugin v1
bosh-history enable '{store}' 100
bosh-bind '^P' history-search-backward
bosh-bind '^N' history-search-forward
bosh-bind '^R' reverse-search-history
replace_input() {{ BOSH_BUFFER='printf widget > {marker}'; BOSH_CURSOR=0; }}
list_files() {{ printf listed > '{listing}'; }}
read_input() {{ printf 'pick> '; read BOSH_BUFFER; BOSH_CURSOR=0; }}
unicode_input() {{ BOSH_BUFFER="printf '日語' > {home / 'unicode-result'}"; BOSH_CURSOR=11; }}
bosh-widget unicode unicode_input
bosh-bind '^U' widget:unicode
bosh-widget picker read_input
bosh-bind '^O' widget:picker
bosh-widget replace replace_input
bosh-widget listing list_files
bosh-bind '^]' widget:replace
bosh-bind Enter empty:listing
''')
    a, b = Session(home, plugin), Session(home, plugin)
    try:
        a.read()
        b.read()
        a.send(f'touch {unwanted}'.encode() + b'\x1d')
        a.read(b'printf widget')
        time.sleep(.05)
        assert not marker.exists() and not unwanted.exists(), 'widget executed input without Enter'
        a.send('\n')
        wait_file(marker, 'widget')
        a.read()
        a.send('\n')
        wait_file(listing, 'listed')
        a.read()
        assert not unwanted.exists()
        tty_result = home / 'tty-result'
        a.send(b'\x0f')
        a.read(b'pick> ')
        a.send(f'printf terminal > {tty_result}\n')
        a.read(b'printf terminal')
        time.sleep(.05)
        assert not tty_result.exists(), 'selection was executed before Enter'
        a.send('\n')
        wait_file(tty_result, 'terminal')
        a.read()
        a.send(b'\x15')
        a.read('日語'.encode())
        a.send('本\n')
        wait_file(home / 'unicode-result', '日本語')
        a.read()
        shared = home / 'shared'
        a.send(f'printf shared-token > {shared}\n')
        wait_file(shared, 'shared-token')
        a.read()
        shared.unlink()
        # Blank Enter is a widget redraw; refresh the already-running second session.
        b.send('\n')
        b.read()
        b.send(b'printf shared\x10')
        b.read(b'shared-token')
        b.send('\n')
        wait_file(shared, 'shared-token')
        b.read()
        secret = home / 'excluded'
        a.send(f' printf hidden-token > {secret}\n')
        wait_file(secret, 'hidden-token')
        a.read()
        a.send('if true\n')
        a.read(b'> ')
        a.send('then printf multiline\n')
        a.read(b'> ')
        a.send('fi\n')
        a.read()
        a.send(b'printf interrupted\x03')
        a.read()
        entries = [json.loads(line) for line in store.read_text().splitlines()]
        assert any('\n' in item and 'multiline' in item for item in entries), entries
        assert not any('hidden-token' in item or 'interrupted' in item or 'must-not-execute' in item for item in entries)
        assert sum('shared-token' in item for item in entries) == 1
        assert store.stat().st_mode & 0o777 == 0o600
        assert store.parent.stat().st_mode & 0o777 == 0o700
        a.send(f'bosh-prompt format "status={{status}}> "\n')
        a.read(b'status=0> ')
        a.send('false\n')
        a.read(b'status=1> ')
        a.send('bosh-bind --remove Enter\n')
        a.read(b'status=0> ')
        listing.unlink()
        a.send('\n')
        a.read(b'status=0> ')
        assert not listing.exists(), 'removed widget binding still ran'
        a.send('bosh-history off\n')
        a.read(b'status=0> ')
        before = store.read_bytes()
        a.send('printf disabled\n')
        a.read(b'status=0> ')
        assert store.read_bytes() == before, 'disabled history accessed the disk'

    finally:
        a.close()
        b.close()

    # A fresh process can search persisted commands with Ctrl-R.
    shared.unlink()
    restarted = Session(home, plugin)
    try:
        restarted.read()
        restarted.send(b'\x12shared-token')
        restarted.read(b'shared-token')
        time.sleep(.05)
        assert not shared.exists()
        restarted.send(b'\r')
        wait_file(shared, 'shared-token')
        restarted.read()
        restarted.send('bosh-history clear\n')
        restarted.read()
        assert store.read_text() == ''
    finally:
        restarted.close()

    repo = home / 'repo with spaces'
    repo.mkdir()
    env = {'HOME': str(home), 'PATH': '/usr/bin:/bin'}
    subprocess.run(['git', 'init', '-q', '-b', 'theme-test', str(repo)], env=env, check=True)
    subprocess.run(['git', '-c', 'user.name=Test', '-c', 'user.email=test@example.invalid',
                    '-c', 'commit.gpgsign=false', 'commit', '--allow-empty', '-qm', 'test'],
                   cwd=repo, env=env, check=True)
    plugin.write_text("# bosh-plugin v1\nbosh-prompt format '{user}|{cwd}|{git}|{status}> '\nbosh-prompt color auto\n")
    a = Session(home, plugin, repo, {'USER': '$(touch nope)\x1b[2J', 'NO_COLOR': '1'})
    try:
        output = a.read(b'|theme-test|0> ')
        assert b'\x1b[2J' not in output
        assert b'$(touch nope)' in output and b'repo with spaces' in output
        assert b'\x1b[36m' not in output
        assert not (repo / 'nope').exists()
    finally:
        a.close()
    # Rendering must not execute a PATH-provided git helper.
    bin_dir = home / 'bin'
    bin_dir.mkdir()
    git = bin_dir / 'git'
    git.write_text('#!/bin/sh\nprintf invoked > git-was-executed\nprintf forged-branch\n')
    git.chmod(0o755)
    started = time.monotonic()
    a = Session(home, plugin, repo, {'PATH': f'{bin_dir}:/usr/bin:/bin'})
    try:
        a.read(b'|theme-test|0> ', timeout=2)
        assert not (repo / 'git-was-executed').exists()
        assert time.monotonic() - started < 2
    finally:
        a.close()
print('OK: widgets, no implicit execution, prefix search, concurrent sessions, private multiline history, prompt status/Git/escaping/no-helper-execution')
