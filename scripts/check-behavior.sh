#!/bin/sh
set -eu

if [ "$#" -ne 1 ] || [ ! -x "$1" ]; then
    echo 'usage: sh scripts/check-behavior.sh /absolute/path/to/bosh' >&2
    exit 2
fi
case "$1" in /*) ;; *) echo 'binary must use an absolute path' >&2; exit 2 ;; esac
BOSH_BIN=$1
export BOSH_BIN
for suite in test_core.py test_security.py test_credentials.py test_login.py test_completion_pty.py test_pty.py test_plugins_pty.py test_interactive_pty.py; do
    timeout 60s python3 "scripts/$suite"
done
