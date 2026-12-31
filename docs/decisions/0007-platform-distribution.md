# Ubuntu, Arch Linux and Homebrew distribution

Status: implementation; macOS runtime validation requires owner-approved CI.

## Decision

Publish experimental versioned GitHub release assets for Ubuntu 24.04 x86_64 and Arch Linux x86_64. Keep the existing package and executable name `bosh-shell`. Offer macOS installation through `MITSUBOSHI/tap/bosh-shell`, a maintained custom Homebrew tap. The formula builds a checksum-verified source release using Cargo.lock; bottles and official repository enrollment are separate work.

The custom project license remains unchanged. Every package, including Homebrew, includes the complete project license and third-party license notices. A private tap avoids implying admission to homebrew/core. No installer changes the login shell, startup configuration, direnv trust, or `/etc/shells`.

## Executable naming amendment (2026-12-31)

For the next release, install the executable as `bosh` and retain `bosh-shell` as a relative compatibility symlink. Package and formula names remain `bosh-shell`. This aligns the command and process name with the project without breaking existing launchers. Debian and Arch declare a conflict with the unrelated `bosh` package; installation must not force-overwrite its files. Published releases and their tap formula remain unchanged until a new version is released. The dotfiles launcher selects the new name only when it identifies the same file as the legacy command, preserving protection against an unrelated PATH command.

## Portability

Use POSIX pipe plus close-on-exec setup in the single-threaded interpreter. Keep Linux's memory-backed heredoc implementation; on macOS use a mode-0600 mkstemp file unlinked before writing, with close-on-exec enabled. Add tests for descriptor flags and the unlinked file's privacy and seek behavior. macOS temporary data is disk-backed and is not claimed to have secure-erasure properties.

Test Apple Silicon and Intel macOS 15 on native runners. Linux cross-target `cargo check` verifies compilation only. Native CI must check debug/release Rust tests, representative behavioral contracts, all PTY suites, and Homebrew install/test/uninstall. The Linux argument-size boundary test remains explicitly Linux-only; it is not silently treated as macOS coverage. Linux-specific process-session cleanup uses procfs; macOS timeout cleanup traverses the process tree using ps.

## Release operation

Existing CI execution gates remain: MITSUBOSHI must approve every job. Tags and release assets identify immutable versions. Linux artifacts can be built and validated locally in disposable distribution containers; a prerelease can describe separately the verified Linux targets and macOS validation still pending. Do not advertise an unexecuted macOS job as a successful runtime check. Subsequent releases must use a new version rather than replacing published artifacts.

An APT repository, AUR account submission and binary Homebrew bottles are not prerequisites for direct package installation. They are not created implicitly or represented as available. Document actual install commands, checksums and architecture limits.

## References

- https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap
- https://docs.brew.sh/Formula-Cookbook
- https://docs.github.com/en/actions/reference/runners/github-hosted-runners
