# Security policy

bosh is designed as a secure, simple shell: minimize implicit execution, keep data separate from code, and make trust decisions explicit. This is a design objective, not a certification. See [the threat model and release gates](decisions/0008-secure-simple-shell.md). It is not a sandbox for external programs or explicitly executed scripts. Programs started by bosh retain the capabilities of the normal user account.

## Trust boundaries

User-entered commands, explicitly loaded scripts, and direnv-authorized configuration are executable code. Environment values and direnv JSON output are data. Ordinary variable expansion must not reevaluate embedded `$(...)` text. POSIX `eval` and `.` remain explicit code-execution mechanisms with their standard meaning.

Standard `set` and `export -p` output is not redacted because compatibility requires their normal behavior. Redaction applies to bosh's explanation interface. It cannot prevent users from displaying values through standard commands or external programs from logging them.

## Current protections

- Reject startup when real and effective UID/GID differ.
- Pass argument vectors and exported environment entries to external programs.
- Non-login noninteractive invocations do not discover startup files. Interactive mode loads the fixed user init.bosh through the validated plugin loader, and login mode additionally loads fixed bosh-specific profiles; --noprofile provides recovery. History remains opt-in.
- Limit environment change history to 1,024 entries without storing values.
- Escape control characters in variable and file names in the explanation interface.
- Reject non-UTF-8 environments and arguments without including their values in diagnostics. Full byte-string handling remains required work.
- Bound syntax, evaluation, and expansion nesting, and some array sizes.
- Validate complete direnv differences before applying them; never authorize configuration automatically.
- Limit direnv execution to 30 seconds and JSON output to 4 MiB. Do not forward configuration stderr verbatim into diagnostics.
- Inspect files without executing configuration; display only regular files of at most 1 MiB.
- Render Git prompt information from bounded metadata reads without starting Git or any PATH helper.
- Escape control/bidi characters in shell diagnostics; ordinary user command output retains shell semantics.
- Reject plugins owned by another non-root user or writable by group/others.
- Mark saved redirection descriptors close-on-exec and separate them from user descriptors.
- Handle write failures through exit status, avoiding output-related panics or retries to another destination.

Regular expressions use libc; terminal editing uses rustyline. Unsafe process and descriptor operations are concentrated primarily in `system.rs`. The shell is single-threaded. Adding worker threads requires redesigning post-fork processing.

## direnv load records

Nested-load records are metadata reported by an explicitly loaded integration helper. They are not a complete audit of arbitrary Bash code or proof of individual variable assignment lines. Unsupported loading methods cannot be traced.

Timeouts stop ordinary direnv evaluation and restore responsiveness. They do not contain malicious configuration that escapes into another session. Authorizing direnv configuration remains a trust decision.

## Dependencies and validation

Rust and direct dependency versions are pinned, and Cargo.lock is committed. Dependencies include libc, serde_json, and rustyline; unnecessary rustyline default features are disabled. Added dependency build scripts were inspected for compiler/target detection and generation within OUT_DIR.

On 2026-12-30, 25 locked packages were queried against the public OSV API, with zero advisory matches. Results are stored in [dependency-audit.json](dependency-audit.json). This does not rule out new vulnerabilities or defects in bosh itself. On 2026-12-31, cargo-audit 0.23.0 checked the current lockfile against RustSec with zero vulnerabilities or warnings. The report is [rustsec-audit.json](rustsec-audit.json). Required Rust CI now runs `cargo audit --deny warnings`; its weekly rerun also needs owner approval. A waiting job is not an audit result.

Future persistent bosh configuration requires ownership and permission checks, conflict detection, and atomic writes. POSIX ENV processing must first be implemented according to the standard.

## Plugins

`bosh-plugin load PATH` explicitly executes trusted local code in the current shell. The loader checks the v1 header, UTF-8, a 1 MiB bound, and regular-file status on the opened descriptor. Nonblocking open avoids waiting for a FIFO writer. The opened plugin must be owned by the current user or root and must not be writable by group or others; the final canonical path component is opened with O_NOFOLLOW. Canonical paths prevent duplicate successful loads and detect active load cycles. These checks do not sandbox plugin code or roll back initialization side effects.

Hooks accept registered function names rather than command strings. Interactive input is passed as a positional argument, not evaluated by the dispatcher. Hook failures preserve the prior status and do not stop later hooks. Explicit exec and external effects remain possible. There is no automatic download or current-directory startup discovery; login mode uses the fixed paths documented in [login startup](login.md). See the [plugin contract](plugins.md).

## Reporting and remaining work

Report vulnerabilities through the repository's [private advisory form](https://github.com/MITSUBOSHI/bosh/security/advisories/new); see [SECURITY.md](../SECURITY.md). Do not place credentials or exploit details for an unfixed issue in a public issue.

No external security audit has been completed. Arbitrary scripts and external programs can consume unbounded CPU/memory or modify user files. General script and command-substitution memory budgets, persistent fuzzing, and stronger unsafe/FFI verification remain outstanding. Use operating-system isolation when running untrusted code. This shell does not promise protection from every current or future vulnerability.

## Command-scoped credentials

The development credential launcher forks before reading private source values, uses an explicit inheritance list and fixed absolute executables, and never evaluates credential file contents. Profile inspection does not resolve values. Provider/target code remains trusted and may retain or disclose supplied secrets; general plugins are not isolated. See [the threat model and limitations](decisions/0009-credential-profiles.md).
