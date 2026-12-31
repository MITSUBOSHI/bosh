#!/usr/bin/env python3
"""Build local Linux package payloads; never install into the host filesystem."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
PACKAGE = 'bosh-shell'


def run(*args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs).strip()


def manifest():
    return tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']


def license_name():
    package = manifest()
    if 'license-file' in package:
        path = (ROOT / package['license-file']).resolve()
        if not path.is_relative_to(ROOT) or not path.is_file():
            raise ValueError('custom license file must exist inside the source tree')
        identifier = package.get('metadata', {}).get('distribution', {}).get('license', '')
        if not re.fullmatch(r'LicenseRef-[A-Za-z0-9.-]+', identifier):
            raise ValueError('custom license requires a distribution LicenseRef identifier')
        return identifier
    return package.get('license', 'LicenseRef-Proprietary')


def license_files():
    return sorted(p for p in ROOT.glob('LICENSE*') if p.is_file())


def copy(source, destination, mode=0o644):
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, destination)
    destination.chmod(mode)


def stage(binary, dest):
    dest = dest.resolve()
    if dest in (Path('/'), ROOT) or (dest.exists() and (not dest.is_dir() or any(dest.iterdir()))):
        raise ValueError('staging destination must be an empty directory, never / or the source root')
    dest.mkdir(parents=True, exist_ok=True)
    copy(binary, dest / 'usr/bin/bosh', 0o755)
    (dest / 'usr/bin/bosh-shell').symlink_to('bosh')
    doc = dest / 'usr/share/doc/bosh-shell'
    copy(ROOT / 'README.md', doc / 'README.md')
    shutil.copytree(ROOT / 'docs', doc / 'docs')
    share = dest / 'usr/share/bosh-shell'
    copy(ROOT / 'integration/direnv.bash', share / 'integration/direnv.bash')
    shutil.copytree(ROOT / 'examples/plugins', share / 'examples/plugins')
    manual = dest / 'usr/share/man/man1/bosh.1.gz'
    manual.parent.mkdir(parents=True, exist_ok=True)
    manual.write_bytes(gzip.compress((ROOT / 'packaging/bosh.1').read_bytes(), mtime=0))
    legal = dest / 'usr/share/licenses/bosh-shell'
    legal.mkdir(parents=True, exist_ok=True)
    for source in license_files():
        copy(source, legal / source.name)
    if not license_files():
        (legal / 'LICENSE-NOT-SELECTED').write_text('No project license selected. Local testing only; do not redistribute.\n')
    metadata = json.loads(run('cargo', 'metadata', '--locked', '--offline', '--format-version', '1', cwd=ROOT))
    notices = []
    for package in metadata['packages']:
        if package['name'] == 'bosh' and package['source'] is None:
            continue
        folder = Path(package['manifest_path']).parent
        notices.append(f"{package['name']} {package['version']}: {package.get('license') or 'UNKNOWN'}\n{package.get('repository') or package['source']}\n")
        for entry in folder.iterdir():
            if entry.is_file() and entry.name.upper().startswith(('LICENSE', 'LICENCE', 'COPYING', 'NOTICE', 'COPYRIGHT')):
                copy(entry, legal / 'dependencies' / f"{package['name']}-{package['version']}" / entry.name)
    (legal / 'THIRD-PARTY-NOTICES').write_text('\n'.join(notices))
    copyright_text = 'bosh: ' + license_name() + '\n\n'
    for source in license_files():
        copyright_text += source.read_text() + '\n'
    copyright_text += (legal / 'THIRD-PARTY-NOTICES').read_text()
    (doc / 'copyright').write_text(copyright_text)


def deb(binary, output):
    if platform.machine() != 'x86_64':
        raise ValueError('only native x86_64 packaging is validated')
    version = manifest()['version']
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='bosh-deb-') as temporary:
        temp = Path(temporary)
        payload = temp / 'payload'
        stage(binary, payload)
        (temp / 'debian').mkdir()
        copy(ROOT / 'packaging/debian/control', temp / 'debian/control')
        deps = run('dpkg-shlibdeps', '-O', str(payload / 'usr/bin/bosh'), cwd=temp)
        depends = next(line.split('=', 1)[1] for line in deps.splitlines() if line.startswith('shlibs:Depends='))
        control = payload / 'DEBIAN'
        control.mkdir()
        size = sum(p.stat().st_size for p in payload.rglob('*') if p.is_file())
        (control / 'control').write_text(
            f'Package: {PACKAGE}\nVersion: {version}-1\nArchitecture: amd64\n'
            'Maintainer: MITSUBOSHI <MITSUBOSHI@users.noreply.github.com>\n'
            'Section: shells\nPriority: optional\nConflicts: bosh\n'
            f'Depends: {depends}\nSuggests: direnv\nInstalled-Size: {(size + 1023) // 1024}\n'
            'Homepage: https://github.com/MITSUBOSHI/bosh\n'
            'Description: experimental Rust shell with environment provenance\n'
            ' POSIX compatibility and zsh-style extensions are under development.\n'
        )
        target = output / f'{PACKAGE}_{version}-1_amd64.deb'
        subprocess.run(['dpkg-deb', '--root-owner-group', '--build', str(payload), str(target)], check=True)
        print(target)


def arch(output):
    version = manifest()['version']
    output.mkdir(parents=True, exist_ok=True)
    archive = output / f'bosh-{version}.tar.gz'
    paths = ['Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'README.md', 'CHANGELOG.md', 'SECURITY.md', 'src', 'tests',
             'scripts', 'packaging', 'docs', 'examples', 'integration']
    paths += [p.name for p in license_files()]
    with archive.open('wb') as raw:
        with gzip.GzipFile(filename='', mode='wb', fileobj=raw, mtime=0) as compressed:
            with tarfile.open(fileobj=compressed, mode='w') as tar:
                for name in paths:
                    path = ROOT / name
                    entries = [path] if path.is_file() else sorted(p for p in path.rglob('*') if p.is_file())
                    for entry in entries:
                        relative = entry.relative_to(ROOT)
                        if entry.is_symlink() or '__pycache__' in relative.parts or entry.name.startswith('.env') or entry.suffix in ('.key', '.pem', '.pyc'):
                            continue
                        info = tar.gettarinfo(str(entry), arcname=f'bosh-{version}/{relative}')
                        info.uid = info.gid = 0
                        info.uname = info.gname = ''
                        info.mtime = 0
                        with entry.open('rb') as source:
                            tar.addfile(info, source)
    text = (ROOT / 'packaging/arch/PKGBUILD.in').read_text()
    text = text.replace('@VERSION@', version).replace('@SHA256@', hashlib.sha256(archive.read_bytes()).hexdigest())
    text = text.replace('@LICENSE@', license_name())
    (output / 'PKGBUILD').write_text(text)
    print(output / 'PKGBUILD')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    for name in ('stage', 'deb'):
        cmd = commands.add_parser(name)
        cmd.add_argument('--binary', type=Path, required=True)
        cmd.add_argument('--dest' if name == 'stage' else '--output', type=Path, required=True)
    commands.add_parser('arch').add_argument('--output', type=Path, required=True)
    commands.add_parser('license-check')
    args = parser.parse_args()
    if args.command == 'stage':
        stage(args.binary.resolve(), args.dest)
    elif args.command == 'deb':
        deb(args.binary.resolve(), args.output.resolve())
    elif args.command == 'arch':
        arch(args.output.resolve())
    else:
        if not license_files() or not ('license' in manifest() or 'license-file' in manifest()):
            raise ValueError('no project license selected')
        print(license_name())


if __name__ == '__main__':
    main()
