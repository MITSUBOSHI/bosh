# Changelog

## 0.2.1 — 2027-01-02 (experimental)

- Load a validated `~/.boshrc` after the XDG interactive initializer. Explicit `--init-plugin` and `--noprofile` suppress automatic loading.

## 0.2.0 — 2027-01-01 (experimental)

- Add getopts with clustered options, attached/separate arguments, OPTIND reset, explicit operands and silent/loud errors.

- Add command lookup/execution bypass (`command -v/-V/-p`) and process-local numeric/symbolic `umask`; include all implemented builtins in completion.

- Support shortest/longest parameter prefix and suffix pattern removal, including quoted patterns; reject invalid wait operands instead of silently succeeding.

- Load validated user init.bosh for non-login interactive sessions, preserving personal settings when starting bosh directly.

- Install the executable as `bosh`, retaining `bosh-shell` as a compatibility link and package name. Declare Debian/Arch conflicts with the unrelated `bosh` package.

- Add a right-aligned prompt and failure-only status token; restore tilde-path and function Tab completion with directory filtering for cd.

- Support login-shell invocation with -l/--login or login argv[0], bosh-specific startup profiles and --noprofile recovery.

- Add explicit command-scoped credential profiles, private file mappings, 1Password delegation, source-only inspection and CLI function-wrapper examples.
- Test parent environment isolation, argument forwarding, source failures and interactive credential-launcher job control.

## 0.1.1 — 2026-12-31 (experimental)

- Make secure, simple operation the primary design goal, with an explicit threat model and release gates.
- Render Git prompt metadata without executing Git or PATH helpers. Worktrees and detached HEAD remain supported; bare repositories and Git environment overrides are not interpreted by the prompt.
- Reject plugins writable by other users or owned by an unrelated non-root user; existing files may need deliberate permission correction before loading.
- Reject FIFO/device inputs in environment file display without blocking; reject files that grow beyond the display limit.
- Escape shell-generated diagnostics, add security regression cases, and gate CI on RustSec dependency audits.
- Add private security reporting guidance. No sandbox or independent security certification is claimed.

## 0.1.0 — 2026-12-31 (experimental)

- Initial experimental shell with POSIX-oriented parsing/execution, zsh-style conditions/arrays, environment provenance and explicit direnv synchronization.
- Native plugins, key bindings, widgets, private shared history and prompt themes.
- Ubuntu 24.04 and Arch Linux x86_64 packages, source downloads and a custom Homebrew source formula.
- macOS portability for Apple Silicon and Intel, with native runtime verification pending owner-approved CI.
- Fixed sourced-file return escaping its caller; added debug/release behavioral and real configuration regression suites.

POSIX and zsh compatibility remain incomplete. This release does not register an APT/AUR repository, provide macOS bottles, or change the user's login shell.
