# Security policy

bosh aims to reduce unintended code evaluation and accidental recording of secrets. It is not a sandbox for external programs or explicitly executed scripts. Programs started by bosh retain the capabilities of the normal user account.

## Trust boundaries

User-entered commands, explicitly loaded scripts, and direnv-authorized configuration are executable code. Environment values and direnv JSON output are data. Ordinary variable expansion must not reevaluate embedded `$(...)` text. POSIX `eval` and `.` remain explicit code-execution mechanisms with their standard meaning.

Standard `set` and `export -p` output is not redacted because compatibility requires their normal behavior. Redaction applies to bosh's explanation interface. It cannot prevent users from displaying values through standard commands or external programs from logging them.

## Current protections

- Reject startup when real and effective UID/GID differ.
- Pass argument vectors and exported environment entries to external programs.
- Do not currently load or persist configuration and command history automatically.
- Limit environment change history to 1,024 entries without storing values.
- Escape control characters in variable and file names in the explanation interface.
- Reject non-UTF-8 environments and arguments without including their values in diagnostics. Full byte-string handling remains required work.
- Bound syntax, evaluation, and expansion nesting, and some array sizes.
- Validate complete direnv differences before applying them; never authorize configuration automatically.
- Limit direnv execution to 30 seconds and JSON output to 4 MiB. Do not forward configuration stderr verbatim into diagnostics.
- Inspect files without executing configuration; display only regular files of at most 1 MiB.
- Mark saved redirection descriptors close-on-exec and separate them from user descriptors.
- Handle write failures through exit status, avoiding output-related panics or retries to another destination.

Regular expressions use libc; terminal editing uses rustyline. Unsafe process and descriptor operations are concentrated primarily in `system.rs`. The shell is single-threaded. Adding worker threads requires redesigning post-fork processing.

## direnv load records

Nested-load records are metadata reported by an explicitly loaded integration helper. They are not a complete audit of arbitrary Bash code or proof of individual variable assignment lines. Unsupported loading methods cannot be traced.

Timeouts stop ordinary direnv evaluation and restore responsiveness. They do not contain malicious configuration that escapes into another session. Authorizing direnv configuration remains a trust decision.

## Dependencies and validation

Rust and direct dependency versions are pinned, and Cargo.lock is committed. Dependencies include libc, serde_json, and rustyline; unnecessary rustyline default features are disabled. Added dependency build scripts were inspected for compiler/target detection and generation within OUT_DIR.

On 2026-12-30, 25 locked packages were queried against the public OSV API, with zero advisory matches. Results are stored in [dependency-audit.json](dependency-audit.json). This does not rule out new vulnerabilities or defects in bosh itself. RustSec verification through cargo-audit and ongoing audits remain release work.

Future persistent bosh configuration requires ownership and permission checks, conflict detection, and atomic writes. POSIX ENV processing must first be implemented according to the standard.

## Plugins

`bosh-plugin load PATH` explicitly executes trusted local code in the current shell. The loader checks the v1 header, UTF-8, a 1 MiB bound, and regular-file status on the opened descriptor. Nonblocking open avoids waiting for a FIFO writer. Canonical paths prevent duplicate successful loads and detect active load cycles. These checks do not sandbox plugin code or roll back initialization side effects.

Hooks accept registered function names rather than command strings. Interactive input is passed as a positional argument, not evaluated by the dispatcher. Hook failures preserve the prior status and do not stop later hooks. Explicit exec and external effects remain possible. There is no automatic download or startup discovery. See the [plugin contract](plugins.md).
