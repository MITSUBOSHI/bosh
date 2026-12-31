#!/usr/bin/env python3
"""Exercise the real binary through a controlling terminal."""
import os
import json
import fcntl
import struct
import termios
import pathlib
import pty
import select
import signal
import time
import tempfile

binary = str(pathlib.Path(os.environ.get('BOSH_BIN', pathlib.Path(__file__).resolve().parents[1] / 'target/debug/bosh')).resolve())
pid, fd = pty.fork()
if pid == 0:
    os.execve(binary, [binary, '-i'], {'PATH': '/usr/bin:/bin', 'HOME': '/tmp', 'TERM': 'xterm'})

fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 240, 0, 0))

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
    with tempfile.TemporaryDirectory(prefix='bosh-redirect-') as directory:
        result = pathlib.Path(directory) / 'result'
        os.write(fd, f'pwd > {directory}/missing/output\n'.encode())
        assert b'bosh: ' in read_until(b'bosh$ ')
        os.write(fd, f'printf recovered > {result}\n'.encode())
        read_until(b'bosh$ ')
        assert result.read_text() == 'recovered'
    with tempfile.TemporaryDirectory(prefix='bosh-credentials-') as directory:
        root = pathlib.Path(directory)
        key = root / 'key'
        key.write_text('synthetic-pty-value')
        key.chmod(0o600)
        profile = root / 'profile.json'
        profile.write_text(json.dumps({'version': 1, 'command': '/bin/sh', 'inherit': [],
            'env': {'TEST_KEY': {'file': str(key), 'format': 'text'}}}))
        profile.chmod(0o600)
        os.write(fd, f"bosh-credential run {profile} -- -c 'read answer; printf received:%s \"$answer\"'\n".encode())
        time.sleep(.15)
        os.write(fd, b'hello\n')
        received = read_until(b'bosh$ ')
        assert b'received:hello' in received, received
        os.write(fd, f"bosh-credential run {profile} -- -c 'sleep 30'\n".encode())
        time.sleep(.15)
        os.write(fd, b'\x1a')
        assert b'job stopped' in read_until(b'bosh$ ')
        os.write(fd, b'bg\n')
        read_until(b'bosh$ ')
        os.write(fd, b'fg\n')
        time.sleep(.15)
        os.write(fd, b'\x03')
        read_until(b'bosh$ ')
        os.write(fd, b'echo credential-recovered\n')
        assert b'credential-recovered' in read_until(b'bosh$ ')
    os.write(fd, b'exit\n')
    deadline = time.monotonic() + 5
    while True:
        child, status = os.waitpid(pid, os.WNOHANG)
        if child:
            assert os.WIFEXITED(status) and os.WEXITSTATUS(status) == 0
            break
        if time.monotonic() > deadline:
            raise AssertionError('shell did not exit')
        time.sleep(.01)
    print('OK: Ctrl-C, Ctrl-Z, bg, fg, terminal recovery, bracketed paste, credential launcher')
finally:
    try:
        os.kill(pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    os.close(fd)
