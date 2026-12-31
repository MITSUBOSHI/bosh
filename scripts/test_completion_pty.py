#!/usr/bin/env python3
"""Exercise actual Tab keys and the right prompt in an isolated terminal."""
import fcntl
import os
from pathlib import Path
import pty
import select
import signal
import struct
import tempfile
import termios
import time

binary = str(Path(os.environ.get('BOSH_BIN', Path(__file__).resolve().parents[1] / 'target/debug/bosh')).resolve())
with tempfile.TemporaryDirectory(prefix='bosh-completion-') as directory:
    home = Path(directory)
    (home / 'sample space').mkdir()
    (home / 'sample-file').touch()
    (home / 'file with spaces').touch()
    (home / 'literal*name').touch()
    (home / 'literalZname').touch()
    plugin = home / 'init.bosh'
    plugin.write_text("# bosh-plugin v1\nbosh-prompt format 'PROMPT{error}> '\nbosh-prompt right '{cwd}'\nbosh-prompt color never\nsamplecmd() { printf 'function:%s\\n' \"$1\"; }\nbosh-bind Tab complete\n")
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(home)
        os.execve(binary, [binary, '--init-plugin', str(plugin), '-i'],
                  {'HOME': str(home), 'PATH': '/usr/bin:/bin', 'TERM': 'xterm'})
    def read(marker, ready=False):
        data = b''
        deadline = time.monotonic() + 5
        while marker not in data or (ready and b'\x1b[?2004h' not in data.split(marker, 1)[1]):
            if time.monotonic() > deadline: raise AssertionError((marker, data))
            if select.select([fd], [], [], .1)[0]: data += os.read(fd, 65536)
        return data
    try:
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 24, 80, 0, 0))
        initial = read(b' ' * 70 + b'~')
        assert b'PROMPT> ' in initial
        os.write(fd, b'\x1b[C')
        os.write(fd, b"cd ~/sam\t\n")
        read(b' ' * 57 + b'~/sample space')
        os.write(fd, b"printf 'DIR:%s\\n' \"$PWD\"\n")
        read(('DIR:' + str(home / 'sample space') + '\r\n').encode(), ready=True)
        os.write(fd, b"sampl\t 'two words'\n")
        read(b'function:two words\r\n', ready=True)
        os.write(fd, b"printf 'FILE:%s\\n' ~/fil\t\n")
        read(('FILE:' + str(home / 'file with spaces') + '\r\n').encode(), ready=True)
        os.write(fd, ("printf 'LITERAL:%s\\n' " + str(home) + "/literal*\t\n").encode())
        read(('LITERAL:' + str(home / 'literal*name') + '\r\n').encode(), ready=True)
        os.write(fd, b'false\n')
        read(b'PROMPT [exit: 1]> ')
        os.write(fd, b'cd\n')
        read(b' ' * 70 + b'~')
        fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 24, 40, 0, 0))
        os.kill(pid, signal.SIGWINCH)
        os.write(fd, b' ')  # trigger redraw even on backends that defer resize
        read(b' ' * 29 + b'~')
        os.write(fd, b'\x15exit\n')
        deadline = time.monotonic() + 5
        while True:
            done, status = os.waitpid(pid, os.WNOHANG)
            if done:
                assert os.waitstatus_to_exitcode(status) == 0
                break
            if time.monotonic() > deadline: raise AssertionError('completion shell did not exit')
            time.sleep(.02)
        print('OK: Tab tilde/directory/file/function completion, right prompt, status, resize')
    finally:
        try: os.kill(pid, signal.SIGKILL)
        except ProcessLookupError: pass
        os.close(fd)
