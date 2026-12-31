# Daily shell compatibility follow-up

Updated: 2027-01-01. These increments do not establish full POSIX conformance.

## Order and progress

1. Reproduced expansion/wait defects: implemented, with differential regression cases.
   - `${name#pattern}`, `${name##pattern}`, `${name%pattern}`, `${name%%pattern}` support shortest/longest removal, quoted patterns and scalar positional parameters.
   - Invalid wait operands return failure without bypassing `||` recovery. Unknown PIDs return 127. Waiting for all children returns zero; waiting for one child preserves its status. `--` is supported.
2. Required builtins: in progress.
   - Implemented `command -v/-V/-p`, function bypass and argument-preserving execution. The default search path comes from the platform, without replacing the caller's PATH.
   - Implemented numeric and symbolic `umask`, including rwx permissions, copying u/g/o permissions and conditional X. Invalid modes preserve the previous mask. Symbolic special permission bits are not supported.
   - Implemented `getopts` with ASCII option specifications, UTF-8 option arguments, clusters, required arguments, explicit argument lists, `--`, silent/loud diagnostics and OPTIND reset. OPTIND starts at 1; resetting it also resets an unfinished cluster. Output variables retain readonly protection.
   - Remaining: alias/unalias with parser-level substitution; trap with deferred signal handling and EXIT/subshell rules. Do not emulate these as ordinary command wrappers.
3. Invocation/options and conformance: pending.
   - `-n`, `set -C`, standard ENV handling, option state and the full clause matrix.
   - Expand the corpus for special-built-in errors, prefix assignments, logical cd, read/IFS, byte/locale boundaries and job status retention.
   - Update the pinned dotfiles regression fixture deliberately to include the current configuration.
4. Command-aware completion: pending.
   - Define a completion provider interface with safe argument handling and explicit execution/trust boundaries, then add representative Git/CLI providers.

## Known limits

Pattern removal is currently scalar; vector and array-subscript removal needs separate zsh comparison coverage. Matching uses the existing pattern engine and UTF-8 boundaries, not a claim of arbitrary-byte/locale conformance. Other parameter/arithmetic operators remain incomplete.

The wait fixes do not implement all job specifications or retention of already reaped interactive job statuses. Command queries do not yet cover aliases or all reserved-word forms. Shell error-continuation semantics for all special builtins remain separate work.

## Validation

Behavioral cases are added to `tests/fixtures/core-cases.json` and compare explicit expected output, status, diagnostics and side effects against both bosh and Bash POSIX mode. The corpus has 54 cases after these increments. Existing Rust, startup, security, credential and PTY suites remain required before deployment. Native macOS CI is separate; local Linux validation must not be described as a macOS pass.
