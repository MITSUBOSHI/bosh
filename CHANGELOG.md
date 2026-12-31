# Changelog

## 0.1.0 — 2026-12-31 (experimental)

- Initial experimental shell with POSIX-oriented parsing/execution, zsh-style conditions/arrays, environment provenance and explicit direnv synchronization.
- Native plugins, key bindings, widgets, private shared history and prompt themes.
- Ubuntu 24.04 and Arch Linux x86_64 packages, source downloads and a custom Homebrew source formula.
- macOS portability for Apple Silicon and Intel, with native runtime verification pending owner-approved CI.
- Fixed sourced-file return escaping its caller; added debug/release behavioral and real configuration regression suites.

POSIX and zsh compatibility remain incomplete. This release does not register an APT/AUR repository, provide macOS bottles, or change the user's login shell.
