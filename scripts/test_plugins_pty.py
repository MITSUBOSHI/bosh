#!/usr/bin/env python3
"""Verify plugin hooks through real interactive input and continuation prompts."""
import os
import pathlib
import pty
import select
import signal
import tempfile
import time

binary = str(pathlib.Path(os.environ.get('BOSH_BIN', pathlib.Path(__file__).resolve().parents[1] / 'target/debug/bosh')).resolve())
with tempfile.TemporaryDirectory(prefix='bosh-plugin-pty-') as directory:
    root = pathlib.Path(directory)
    events = root / 'events'
    source = root / 'input'
    result = root / 'result'
    plugin = root / 'plugin.bosh'
    plugin.write_text(f'''# bosh-plugin v1
before_prompt() {{ printf 'P:%s\\n' "$?" >> {events}; }}
before_command() {{ printf 'E:%s\\n' "$?" >> {events}; printf '%s' "$1" > {source}; return 9; }}
bosh-hook add precmd before_prompt
bosh-hook add preexec before_command
''')
    pid, fd = pty.fork()
    if pid == 0:
        os.execve(binary, [binary, '-i'], {
            'PATH': '/usr/bin:/bin', 'HOME': directory, 'TERM': 'xterm',
        })

    def read_until(expected):
        deadline = time.monotonic() + 5
        data = b''
        while expected not in data:
            if time.monotonic() >= deadline:
                raise AssertionError((expected, data))
            if select.select([fd], [], [], 0.05)[0]:
                data += os.read(fd, 65536)
        return data

    def wait_events(expected):
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            if events.exists() and events.read_text() == expected:
                return
            time.sleep(0.01)
        raise AssertionError(events.read_text() if events.exists() else 'no events')

    try:
        read_until(b'bosh$ ')
        os.write(fd, f'bosh-plugin load {plugin}\n'.encode())
        wait_events('P:0\n')
        read_until(b'bosh$ ')
        os.write(fd, b'false\n')
        wait_events('P:0\nE:0\nP:1\n')
        read_until(b'bosh$ ')
        command = f'printf "%s" "$?" > {result}\n'
        os.write(fd, command.encode())
        wait_events('P:0\nE:0\nP:1\nE:1\nP:0\n')
        read_until(b'bosh$ ')
        assert result.read_text() == '1'
        assert source.read_text() == command
        os.write(fd, b'if true\n')
        read_until(b'> ')
        assert events.read_text() == 'P:0\nE:0\nP:1\nE:1\nP:0\n'
        os.write(fd, b'then true; fi\n')
        wait_events('P:0\nE:0\nP:1\nE:1\nP:0\nE:0\nP:0\n')
        read_until(b'bosh$ ')
        assert source.read_text() == 'if true\nthen true; fi\n'
        os.write(fd, b'exit\n')
        deadline = time.monotonic() + 5
        while True:
            child, status = os.waitpid(pid, os.WNOHANG)
            if child:
                assert os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0
                break
            if time.monotonic() >= deadline:
                raise AssertionError('shell did not exit')
            time.sleep(0.01)
        print('OK: plugin hooks, status preservation, input arguments, continuation prompts')
    finally:
        try:
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)
        except ProcessLookupError:
            pass
        os.close(fd)
