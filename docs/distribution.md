# Linux distribution design

Date: 2026-12-31. Status: packaging foundation; repository enrollment is separate.

## Names and scope

The project remains bosh. Distribution packages and the installed executable use `bosh-shell`, because Debian already ships an unrelated `bosh` at `/usr/bin/bosh`. Never overwrite it, claim `Provides: bosh`, or replace `/bin/sh`. Source builds still produce `target/release/bosh`.

Initial package validation targets x86_64 Linux: Debian 12, Ubuntu 24.04, and Arch rolling. Other architectures require native build and execution tests before advertising support. Build Debian binaries inside the oldest supported Debian runtime and derive shared-library dependencies with dpkg-shlibdeps; do not package an Arch-built binary as a broadly compatible Debian binary.

## Shared payload

- `/usr/bin/bosh-shell`: executable.
- `/usr/share/man/man1/bosh-shell.1.gz`: command manual.
- `/usr/share/doc/bosh-shell/`: README and English design/status documentation.
- `/usr/share/bosh-shell/`: explicit direnv helper and example plugins.
- `/usr/share/licenses/bosh-shell/`: project license and dependency notices.

Packages do not modify user startup files, `/etc/shells`, default shells, or plugin authorization. There are no maintainer scripts. Installation and removal must leave existing shell configuration untouched. This is an experimental shell, not a declaration of full POSIX conformance.

## Build and validation

`scripts/package.py` provides shared staging, Debian binary packaging, and Arch build-input generation. Version data comes from Cargo.toml. Arch source archives contain an explicit source-directory allowlist, excluding build output, VCS data, environment files, and keys. A generated PKGBUILD carries the archive's SHA-256 checksum rather than SKIP. The build uses the pinned Rust toolchain and Cargo.lock; Cargo dependencies are fetched before the offline build/check phases.

CI runs Rust checks and package installation/removal inside disposable Debian and Arch containers. A separate Ubuntu container checks the Debian-built package. The host's installed packages and login shell are not modified. Workflow artifacts are test packages, not an official distribution release.

The project license must be explicitly selected before redistribution. The [licensing policy requirements](licensing-policy.md) record the owner's intent to permit workplace use while restricting commercial derivative products and commercial embedding. Package redistribution exceptions still need to be defined. Until then, packaging may be tested locally with a clearly labeled unlicensed artifact; public release and AUR submission remain blocked. Dependency licenses and notices must travel with statically linked Rust code.

## Release progression

1. Verify the selected license, package names, supported systems, and clean versioned source.
2. Build and test `.deb` and `.pkg.tar.zst` artifacts, including install, upgrade/reinstall, removal, and file ownership checks.
3. Attach tested artifacts and checksums to a versioned GitHub release. Never reuse a published version for changed code.
4. Configure an HTTPS APT repository with Packages/Release metadata, signed InRelease/Release.gpg, a dedicated key, and a deb822 source using Signed-By. Document key rotation and distribution support. No production signing keys are created or stored by this change.
5. Prepare a release-specific PKGBUILD with an immutable public source URL and checksum, regenerate `.SRCINFO`, check AUR naming/ownership, and submit through an authorized maintainer account. Local generated build inputs are not yet an AUR listing.
6. Reassess official archive eligibility against the final license. The intended commercial restrictions exclude Debian main eligibility; other archive sections or distributions require separate review and are not promised.

An independent APT repository must be registered before `apt install bosh-shell` works. AUR entries are build recipes, not an Arch official binary repository. No remote package registry is automatically published by this implementation.

## References

- [Existing Debian bosh](https://packages.debian.org/sid/bosh)
- [dpkg-deb](https://manpages.debian.org/bookworm/dpkg/dpkg-deb.1.en.html)
- [dpkg-shlibdeps](https://manpages.debian.org/bookworm/dpkg-dev/dpkg-shlibdeps.1.en.html)
- [Arch PKGBUILD](https://man.archlinux.org/man/PKGBUILD.5.en)
- [Third-party APT repositories](https://wiki.debian.org/DebianRepository/UseThirdParty)

## Local commands

Build and test Debian packaging inside a container:

```sh
docker build -f packaging/debian/Dockerfile -t bosh-package-debian:test .
mkdir -p dist/debian
container=$(docker create bosh-package-debian:test)
docker cp "$container:/out/." dist/debian/
docker rm "$container"
```

Build and test Arch packaging inside a clean container:

```sh
docker build -f packaging/arch/Dockerfile -t bosh-package-arch:test .
mkdir -p dist/arch-container
container=$(docker create bosh-package-arch:test)
docker cp "$container:/out/." dist/arch-container/
docker rm "$container"
```

On Arch, the source recipe can also be generated locally. Install the build prerequisites from the PKGBUILD (base-devel, rustup, python, zsh, and direnv), then run:

```sh
python3 scripts/package.py arch --output dist/arch
cd dist/arch
makepkg --cleanbuild
makepkg --printsrcinfo > .SRCINFO
```

The generated recipe uses a local source archive with a computed checksum. It is suitable for testing and must be adapted to a release URL before AUR submission. The native Arch runtime dependencies are glibc and libgcc; gcc-libs is no longer the appropriate aggregate dependency for this binary.

After reviewing the experimental-package limitations, users can install the generated artifacts explicitly:

```sh
# Debian / Ubuntu
sudo apt install ./bosh-shell_0.1.0-1_amd64.deb
# Arch Linux
sudo pacman -U ./bosh-shell-0.1.0-1-x86_64.pkg.tar.zst
# Run as a child shell
bosh-shell
```

These are local artifact examples, not currently published release download instructions. `apt install bosh-shell` without a file path will not work until an APT repository is published and configured. No AUR package is registered yet.

## Verification record

On 2026-12-31, native Arch makepkg generation succeeded. Clean Debian 12 and Arch containers passed the 54 Rust tests and both PTY suites, generated packages, and completed installation, same-version reinstallation, plugin loading, and removal. A Debian-built package also passed installation/reinstallation/removal on Ubuntu 24.04. `/etc/shells` remained unchanged. Three packaging tests cover payload layout, destination guards, and reproducible/checksummed Arch source archives. Different-version upgrades, ARM builds, repository signing/distribution, and official repository review remain future work.
