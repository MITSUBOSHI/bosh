#!/usr/bin/env python3
"""Render a Homebrew formula for a checksum-verified source archive."""
import argparse
import hashlib
from pathlib import Path
import re
import tomllib
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parents[1]


def render(archive, url):
    parsed = urlparse(url)
    if parsed.scheme not in ('https', 'file') or any(c in url for c in ('"', '\\', '\n', '\r', '#')):
        raise ValueError('expected an HTTPS release URL or local file URL without Ruby interpolation')
    version = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['version']
    if not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', version):
        raise ValueError('release version must have three numeric components')
    toolchain = tomllib.loads((ROOT / 'rust-toolchain.toml').read_text())['toolchain']['channel']
    if not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', toolchain):
        raise ValueError('toolchain must be a pinned stable version')
    text = (ROOT / 'packaging/homebrew/bosh-shell.rb.in').read_text()
    return text.replace('@TOOLCHAIN@', toolchain).replace('@URL@', url).replace('@VERSION@', version).replace(
        '@SHA256@', hashlib.sha256(archive.read_bytes()).hexdigest())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--archive', type=Path, required=True)
    parser.add_argument('--url', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(render(args.archive, args.url))
