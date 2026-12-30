#!/usr/bin/env python3
"""Exercise the real binary through a controlling terminal."""
import os
import pathlib
import pty
import select
import signal
import time
import tempfile

binary = str(pathlib.Path(__file__).resolve().parents[1] / 'target/debug/bosh')
pid, fd = pty.fork()
if pid == 0:
    os.execve(binary, [binary, '-i'], {'PATH': '/usr/bin:/bin', 'HOME': '/tmp', 'TERM': 'xterm'})

def read_until(expected, seconds=5):
    deadline = time.monotonic() + seconds
    data = b''
    while expected not in data:
        if time.monotonic() >= deadline:
            raise AssertionError((expected, data))
        if select.select([fd], [], [], 0.1)[0]:
            data += os.read(fd, 65536)
    return data

try:
    read_until(b'bosh$ ')
    os.write(fd, b'sleep 30\n')
    time.sleep(0.15)
    os.write(fd, b'\x03')
    read_until(b'bosh$ ')
    os.write(fd, b'echo alive\n')
    assert b'alive' in read_until(b'bosh$ ')
    os.write(fd, b'sleep 30\n')
    time.sleep(0.15)
    os.write(fd, b'\x1a')
    read_until(b'bosh$ ')
    os.write(fd, b'bg\n')
    read_until(b'bosh$ ')
    os.write(fd, b'fg\n')
    time.sleep(0.15)
    os.write(fd, b'\x03')
    read_until(b'bosh$ ')
    with tempfile.TemporaryDirectory(prefix='bosh-paste-') as directory:
        marker=pathlib.Path(directory)/'executed'
        os.write(fd, b'\x1b[200~' + f'touch {marker}\n'.encode() + b'\x1b[201~')
        time.sleep(0.15)
        assert not marker.exists(), 'bracketed paste executed without Enter'
        os.write(fd, b'\n')
        deadline=time.monotonic()+5
        while not marker.exists() and time.monotonic()<deadline:
            time.sleep(0.01)
        assert marker.exists()
        read_until(b'bosh$ ')
    os.write(fd, b'exit\n')
    _, status = os.waitpid(pid, 0)
    assert os.WIFEXITED(status)
    print('OK: Ctrl-C, Ctrl-Z, bg, fg, terminal recovery, bracketed paste')
finally:
    try:
        os.kill(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    os.close(fd)
