#!/usr/bin/env python3
"""Check package payloads and reproducible Arch source inputs without installing."""
import hashlib
import importlib.util
from pathlib import Path
import tarfile
import tempfile
import unittest

spec = importlib.util.spec_from_file_location('packaging_tool', Path(__file__).with_name('package.py'))
packaging = importlib.util.module_from_spec(spec)
spec.loader.exec_module(packaging)


class PackagingTests(unittest.TestCase):
    def test_staged_layout_installs_bosh_and_legacy_alias(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'payload'
            packaging.stage(packaging.ROOT / 'target/release/bosh', root)
            self.assertTrue((root / 'usr/bin/bosh-shell').stat().st_mode & 0o111)
            self.assertTrue((root / 'usr/bin/bosh').stat().st_mode & 0o111)
            self.assertTrue((root / 'usr/bin/bosh-shell').is_symlink())
            self.assertEqual((root / 'usr/bin/bosh-shell').readlink(), Path('bosh'))
            self.assertFalse((root / 'bin/sh').exists())
            self.assertFalse((root / 'etc').exists())
            for item in ('usr/share/man/man1/bosh.1.gz',
                         'usr/share/doc/bosh-shell/copyright',
                         'usr/share/bosh-shell/integration/direnv.bash',
                         'usr/share/bosh-shell/examples/plugins/project.plugin.bosh',
                         'usr/share/licenses/bosh-shell/THIRD-PARTY-NOTICES'):
                self.assertTrue((root / item).is_file(), item)
            self.assertTrue(list((root / 'usr/share/licenses/bosh-shell/dependencies').glob('*/*')))
            adopted = (packaging.ROOT / 'LICENSE').read_text()
            self.assertIn('cyberattacks or any violent purpose', adopted)
            self.assertEqual((root / 'usr/share/licenses/bosh-shell/LICENSE').read_text(), adopted)
            copyright_text = (root / 'usr/share/doc/bosh-shell/copyright').read_text()
            self.assertIn('LicenseRef-bosh-use-restricted', copyright_text)
            self.assertIn(adopted, copyright_text)
            self.assertFalse((root / 'usr/share/licenses/bosh-shell/LICENSE-NOT-SELECTED').exists())
            with self.assertRaises(ValueError):
                packaging.stage(packaging.ROOT / 'target/release/bosh', root)

    def test_arch_archive_has_checksum_and_is_reproducible(self):
        with tempfile.TemporaryDirectory() as tmp:
            output = Path(tmp)
            packaging.arch(output)
            archive = next(output.glob('*.tar.gz'))
            first = archive.read_bytes()
            packaging.arch(output)
            self.assertEqual(first, archive.read_bytes())
            recipe = (output / 'PKGBUILD').read_text()
            self.assertIn(hashlib.sha256(first).hexdigest(), recipe)
            self.assertNotIn('SKIP', recipe)
            self.assertIn("conflicts=('bosh')", recipe)
            self.assertNotIn('@VERSION@', recipe)
            self.assertIn("license=('LicenseRef-bosh-use-restricted')", recipe)
            with tarfile.open(archive) as tar:
                names = tar.getnames()
            self.assertTrue(any(n.endswith('/Cargo.lock') for n in names))
            self.assertTrue(any(n.endswith('/LICENSE') for n in names))
            self.assertFalse(any('/target/' in n or '/.git/' in n or '/dist/' in n for n in names))

    def test_homebrew_recipe_pins_archive_and_preserves_license_payload(self):
        spec = importlib.util.spec_from_file_location('homebrew', Path(__file__).with_name('homebrew.py'))
        homebrew = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(homebrew)
        with tempfile.TemporaryDirectory() as tmp:
            archive = Path(tmp) / 'source.tar.gz'
            archive.write_bytes(b'fixture')
            text = homebrew.render(archive, 'https://example.com/source.tar.gz')
            self.assertIn(hashlib.sha256(b'fixture').hexdigest(), text)
            self.assertIn('license "LicenseRef-bosh-use-restricted"', text)
            self.assertIn('scripts/package.py', text)
            self.assertIn('prefix.install "brew-stage/usr/share"', text)
            self.assertNotIn('@VERSION@', text)
            for url in ['http://example.com/source', 'https://example.com/#{system("bad")}',
                        'https://example.com/"', 'https://example.com/\n']:
                with self.assertRaises(ValueError):
                    homebrew.render(archive, url)

    def test_staging_rejects_root_and_source_directory(self):
        for root in (Path('/'), packaging.ROOT):
            with self.assertRaises(ValueError):
                packaging.stage(packaging.ROOT / 'target/release/bosh', root)


if __name__ == '__main__':
    unittest.main()
