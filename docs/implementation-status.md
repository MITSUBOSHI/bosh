# Implementation status

Updated: 2027-01-01.

A development version builds with Rust 1.101.0. POSIX compatibility, zsh-style conditions and arrays, and secure daily use remain required, but the overall acceptance criteria have not been met.

## Verified scope

| Category | Implemented and tested behavior |
|---|---|
| Execution | External commands, arguments, quoting, variables, export, readonly, unset, cd, pwd, exec, exit status |
| Control flow | AND/OR, if, case, for, while/until, functions, groups, subshells |
| I/O | Pipelines, redirections, descriptor duplication, here-documents, command substitution |
| Options | Basic nounset, noglob, errexit, and pipefail behavior |
| zsh extensions | One-based and negative indices, index-zero reads and rejected assignments, array expansion, slices, basic associative arrays |
| Conditions | Strings, glob patterns, basic file predicates, numeric comparisons, logical operations, short-circuiting, POSIX regex and MATCH/match |
| Interactive use | Line editing, native widgets/key bindings, basic completion, opt-in shared history, prompt themes, bracketed paste, foreground jobs, interruption, suspension and resumption |
| Environment explanation | Sources for inherited values, user assignments, explicitly loaded files, and direnv changes; values redacted in explanations |
| Plugins | Explicit local v1 plugin loading, canonical-path deduplication, cycle detection, listing, and ordered precmd/preexec function hooks |
| direnv | Explicit JSON synchronization, unloading, optional helper-based file paths, file display and editor launch |

These entries describe tested inputs, not exhaustive coverage of each feature's specification.

## Outstanding requirements

POSIX work includes the complete clause matrix and corresponding tests. Aliases, trap, full invocation-option coverage, ENV startup processing, all parameter and arithmetic operators, backslash and IFS edge cases, and non-UTF-8 byte handling are incomplete. Prefix assignments for functions and special built-ins, read, logical cd paths, and error-continuation rules need further conformance checks.

Unset and empty values are distinct. `export X` and `readonly X` preserve the unset state and list it without an assignment. Exported unset variables are omitted from child environments; assigning a value later retains the export attribute. Regression tests cover this behavior.

Required zsh extension work includes extended globbing, all file predicates, array subscript flags and slice assignment, special-parameter interactions, regex mbegin/mend, and complete capture-count handling. Implemented arrays and `[[ ... ]]` do not establish general zsh compatibility.

Daily-use work still includes safe persistent configuration editing, full startup rules, and validation of all job termination patterns. Explicit startup plugins, opt-in shared history, native editing widgets, safe prompt themes, and hook-based pre-prompt direnv synchronization are implemented. File-level provenance is recorded, but assignment line numbers and previous-value display are not implemented.

## Validation

`cargo test` runs generated malformed-parser inputs, shell execution tests, and direnv integration tests. Parser coverage includes 6,400 deterministically generated inputs checked for panics. Differential tests use installed zsh 5.9.1 with `-f` to disable personal startup files. direnv tests use version 2.37.1 with authorization data isolated in temporary directories.

PTY tests cover Ctrl-C, Ctrl-Z, bg, fg, terminal recovery, and pasted content remaining unexecuted until Enter. Full POSIX conformance testing, extended daily-use evaluation, and an external security audit have not been performed.

Review findings resulted in fixes and regression tests for duplicate right-hand-side evaluation, lost descriptors, read-ahead in read, exec continuing instead of replacing the process, and panics on write failures.

## Next steps

1. Complete the POSIX clause matrix and capture missing or mismatched behavior in tests.
2. Complete expansion, startup processing, and special built-ins.
3. Expand the zsh conditions/arrays matrix and resolve differences with comparison tests.
4. Implement configuration management and automatic direnv integration, then satisfy daily-use checkpoints.

Working increments and completion of all requirements are tracked separately.

## Prefix assignment verification

Later assignment right-hand sides can see earlier assignments. Ordinary command arguments expand before prefix assignments take effect. Temporary assignments for ordinary commands restore values, export/readonly attributes, and source metadata after success or failure. Regression cases include append syntax, array indices, repeated target names, and attribute-only variables. Scalar evaluation order was also compared with Bash POSIX mode. dash was unavailable and was not tested.

Validation: 44 tests, fmt, Clippy, release build, and PTY tests passed. Complete verification of redirection ordering and special-built-in/function details remains outstanding.

## Plugin increment

The initial [plugin contract](plugins.md) is implemented with a runnable example. Tests cover loading, source metadata, duplicate/cyclic loads, return/failure/retry, invalid syntax and headers, UTF-8 and size limits, non-regular files, hook registration, state preservation, and non-interactive isolation. A dedicated PTY test verifies callback timing, original input arguments, status preservation, and continuation prompts. General startup discovery, dependency management, native extensions, and zsh-specific completion/widgets remain outside this API.

Plugin increment validation: 54 Rust tests, fmt, Clippy, release build, existing PTY checks, and plugin PTY checks passed.

## Linux packaging increment (2026-12-31)

Debian/Ubuntu and Arch package construction is implemented for x86_64 under the non-conflicting package and executable name `bosh-shell`. Container tests cover Rust/PTY checks, package creation, installation, same-version reinstallation, plugin loading, removal, and unchanged `/etc/shells`. Three packaging tests validate layout, destination guards, and checksummed reproducible source input. See [distribution](distribution.md) for exact environments, commands, and remaining license/repository/architecture work. APT and AUR publication has not been performed.

## License adoption (2026-12-31)

The root LICENSE now contains MIT-derived permissions plus a direct/indirect cyberattack and violent-purpose restriction. This replaces the earlier never-adopted commercial-productization draft. Cargo references the license file, and Arch metadata uses `LicenseRef-bosh-use-restricted`. Package tests verify full license inclusion and correct identification. This is not standard MIT or OSI-approved open source, and the restriction has not received professional legal review.

## Explicit startup increment (2026-12-31)

`--init-plugin PATH -i` initializes interactive sessions through the existing validated plugin loader before the first prompt. Missing/invalid plugins and initialization failures stop startup. No implicit configuration discovery, POSIX ENV processing, or login-shell support is added. Integration tests cover initialization, argument preservation, invalid invocation, failure, and exit. This enables a dedicated bosh dotfiles session without claiming general zsh compatibility.

## Native interactive features (2026-12-31)

The [interactive design](interactive.md) defines bosh-bind, bosh-widget, bosh-history, and bosh-prompt. Widgets run trusted shell functions outside raw terminal mode, preserve the caller's status/arguments, and return edited UTF-8 text without implicit execution. History is memory-only by default; explicit persistence uses private files, bounded locking, merge-before-write, and atomic JSONL replacement. Prompt tokens are not evaluated as shell code; control characters are escaped and Git queries are bounded. Dotfiles enables these features and maps its history/navigation keys to native equivalents.

Tests cover concurrent history writers, active session sharing and restart, malformed/unsafe storage, exclusion and clearing, Unicode cursors, input replacement, interactive callback terminal use, Git/status themes, and timeout/escape handling. ZLE API compatibility, sheldon plugins, right prompts, and full shell conformance remain incomplete.

## Credential profiles (after v0.1.1)

Explicit `bosh-credential inspect/run` supports private text, top-level JSON string and literal dotenv sources, plus delegation to an absolute 1Password CLI. Function wrappers preserve CLI argument boundaries. Secret files are read in a child, with allowlisted environment inheritance; parent variables remain unchanged. Synthetic failure tests and PTY job-control tests are included. Actual provider accounts, CLI authentication and macOS runtime integration have not been exercised. LastPass, encrypted vault files and SSH/OTP remain planned. See [usage](credentials.md).

## Login-shell increment (after v0.1.1)

Login mode supports -l/--login, login argv[0], combined l/i/c/s flags, fixed system/user bosh plugin paths and --noprofile recovery. Interactive sessions, including plain terminal invocation, load init.bosh; non-login noninteractive execution is unchanged. The earlier explicit-only startup increment is superseded for interactive sessions. No automatic POSIX/zsh profile loading, logout scripts or account-shell change. See [login usage](login.md).

## Compatibility follow-up (2027-01-01)

Scalar parameter prefix/suffix pattern removal and wait error/status fixes are implemented. New builtins include command lookup/bypass, umask and getopts. The ordered follow-up, acceptance scope and remaining gaps are recorded in [daily shell compatibility work](tasks/daily-shell-gaps.md). These increments do not complete T16, T18 or POSIX conformance.
