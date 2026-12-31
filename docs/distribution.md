# Linux and macOS distribution

Date: 2026-12-31. Status: experimental direct downloads and Homebrew tap; official repository enrollment is separate.

## Names and scope

Development packages install the executable as `bosh`, with `bosh-shell` as a relative compatibility symlink. The package and Homebrew formula remain named `bosh-shell`. Debian and Arch packages declare a conflict with the unrelated `bosh` package; never force-overwrite another package, claim `Provides: bosh`, or replace `/bin/sh`. Source builds produce `target/release/bosh`. Published v0.1.1 packages and the current tap still install only `bosh-shell`; their installation examples below remain valid until the next release.

Initial package validation targets x86_64 Linux: Debian 12, Ubuntu 24.04, and Arch rolling. Other architectures require native build and execution tests before advertising support. Build Debian binaries inside the oldest supported Debian runtime and derive shared-library dependencies with dpkg-shlibdeps; do not package an Arch-built binary as a broadly compatible Debian binary.

## Shared payload

- `/usr/bin/bosh`: executable.
- `/usr/bin/bosh-shell`: compatibility symlink to `bosh`.
- `/usr/share/man/man1/bosh.1.gz`: command manual.
- `/usr/share/doc/bosh-shell/`: README and English design/status documentation.
- `/usr/share/bosh-shell/`: explicit direnv helper and example plugins.
- `/usr/share/licenses/bosh-shell/`: project license and dependency notices.

Packages do not modify user startup files, `/etc/shells`, default shells, or plugin authorization. There are no maintainer scripts. Installation and removal must leave existing shell configuration untouched. This is an experimental shell, not a declaration of full POSIX conformance.

## Build and validation

`scripts/package.py` provides shared staging, Debian binary packaging, and Arch build-input generation. Version data comes from Cargo.toml. Arch source archives contain an explicit source-directory allowlist, excluding build output, VCS data, environment files, and keys. A generated PKGBUILD carries the archive's SHA-256 checksum rather than SKIP. The build uses the pinned Rust toolchain and Cargo.lock; Cargo dependencies are fetched before the offline build/check phases.

CI runs Rust checks and package installation/removal inside disposable Debian and Arch containers. A separate Ubuntu container checks the Debian-built package. The host's installed packages and login shell are not modified. Workflow artifacts are test packages. Versioned GitHub prereleases separately carry explicitly validated assets and their SHA-256 checksums.

The adopted [LICENSE](../LICENSE) is MIT-derived with a use restriction, identified as `LicenseRef-bosh-use-restricted`. It permits redistribution and commercial use subject to its prohibition on direct or indirect use for cyberattacks or any violent purpose. The [licensing policy](licensing-policy.md) supersedes the earlier commercial-productization proposal. Packages must include the complete custom license and dependency notices. Metadata validation is not a substitute for dependency-license and legal review.

## Release progression

1. Verify the selected license, package names, supported systems, and clean versioned source.
2. Build and test `.deb` and `.pkg.tar.zst` artifacts, including install, upgrade/reinstall, removal, and file ownership checks.
3. Attach tested artifacts and checksums to a versioned GitHub release. Never reuse a published version for changed code.
4. Configure an HTTPS APT repository with Packages/Release metadata, signed InRelease/Release.gpg, a dedicated key, and a deb822 source using Signed-By. Document key rotation and distribution support. No production signing keys are created or stored by this change.
5. Prepare a release-specific PKGBUILD with an immutable public source URL and checksum, regenerate `.SRCINFO`, check AUR naming/ownership, and submit through an authorized maintainer account. Local generated build inputs are not yet an AUR listing.
6. Reassess official archive eligibility against the final license. The adopted use restrictions exclude Debian main eligibility; other archive sections or distributions require separate review and are not promised.

An independent APT repository must be registered before `apt install bosh-shell` works. AUR entries are build recipes, not an Arch official binary repository. The custom Homebrew tap is separate from homebrew/core. APT and AUR registration are not performed.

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
sudo apt install ./bosh-shell_0.1.1-1_amd64.deb
# Arch Linux
sudo pacman -U ./bosh-shell-0.1.1-1-x86_64.pkg.tar.zst
# Run as a child shell
bosh-shell
```

The same filenames are used by the v0.1.1 experimental release; download assets and SHA256SUMS from its GitHub release page and verify the checksums before installing. `apt install bosh-shell` without a file path will not work until an APT repository is published and configured. No AUR package is registered yet.

## Verification record

On 2026-12-31, native Arch makepkg generation succeeded. Clean Debian 12 and Arch containers passed the 54 Rust tests and both PTY suites, generated packages, and completed installation, same-version reinstallation, plugin loading, and removal. A Debian-built package also passed installation/reinstallation/removal on Ubuntu 24.04. `/etc/shells` remained unchanged. Three packaging tests cover payload layout, destination guards, and reproducible/checksummed Arch source archives. Different-version upgrades, ARM builds, repository signing/distribution, and official repository review remain future work.

## Homebrew on macOS

```sh
brew install MITSUBOSHI/tap/bosh-shell
brew test MITSUBOSHI/tap/bosh-shell
bosh-shell
# To remove:
brew uninstall bosh-shell
```

The formula in [MITSUBOSHI/homebrew-tap](https://github.com/MITSUBOSHI/homebrew-tap) downloads the versioned source archive with a fixed checksum. It builds with the exact toolchain in rust-toolchain.toml via the Homebrew rustup dependency, using isolated build-time Cargo/rustup directories. This avoids depending on Homebrew's Rust formula catching up to our minimum compiler version. Python is a build-only dependency for shared package staging. The installed payload includes the manual, integration examples, full custom license, and dependency notices. There is no prebuilt bottle yet.

Apple Silicon and Intel macOS 15 have dedicated native CI jobs covering Rust tests, behavioral and PTY suites, and Homebrew installation/test/removal. Both targets pass cross-target compilation on Linux; native execution remains unverified until MITSUBOSHI approves those runs. The source formula is experimental and must not be described as macOS runtime-certified. Linux's explicit oversized-argument boundary case is excluded on macOS because OS limits differ; all remaining core cases run there.

## Publishing a new version

1. Update Cargo.toml/Cargo.lock and release documentation with a new immutable version. Never overwrite existing public assets.
2. Run the complete Rust/behavior suites and both packaging Dockerfiles. Extract their `/out` files into a clean release directory; verify the Debian package in Ubuntu 24.04 too.
3. Generate the source archive with `python3 scripts/package.py arch --output DIRECTORY`. Generate its tap formula with `python3 scripts/homebrew.py --archive DIRECTORY/bosh-VERSION.tar.gz --url https://github.com/MITSUBOSHI/bosh/releases/download/vVERSION/bosh-VERSION.tar.gz --output DIRECTORY/bosh-shell.rb`.
4. Commit and tag the exact source used for the builds. Publish an experimental GitHub release with binaries, source archive, PKGBUILD, .SRCINFO and SHA256SUMS. State which native platforms were actually validated.
5. Update the tap formula to the published source URL/checksum and retain owner review. Approve and inspect native macOS CI before claiming macOS runtime support or publishing bottles.

The distribution decisions and temporary-file security tradeoff are documented in [ADR 0007](decisions/0007-platform-distribution.md). Homebrew integration follows the [official tap guide](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap).
