# POSIX compatibility policy

Updated: 2026-12-30. POSIX compatibility is mandatory. Implementation is in progress; conformance verification is incomplete.

## Baseline and scope

The design baseline is POSIX.1-2024 (The Open Group Base Specifications Issue 8), covering the Shell Command Language, `sh` invocation and execution, and applicable shell utilities. Interactive commands and scripts share the same standard evaluation rules.

This is not a project to certify an entire operating system. External utilities such as `awk` and `sed` need not be reimplemented; required runtime utilities will be documented. Shell-state operations and special built-ins belong inside the shell. T01 will map supported operating systems and optional standard features.

### Coverage categories

This is a planning taxonomy, not a substitute for the full standard. T01 must produce a clause-by-clause matrix from the normative text and utility specifications.

| Category | Scope |
|---|---|
| Input and grammar | Token recognition, quoting, comments, reserved words, aliases, line continuation, syntax errors |
| Expansion | Tilde, parameters, command substitution, arithmetic, IFS splitting, pathname expansion, quote removal |
| Control structures | Lists, AND/OR, pipelines, asynchronous execution, if, case, for, while, until, functions, groups, subshells |
| I/O | Here-documents, descriptor duplication and closure, input/output, append, redirection order and failures |
| Environment and state | Prefix assignments, export, readonly, unset, positional and special parameters, subshell isolation |
| Built-ins and utilities | All special built-ins and applicable specifications for cd, pwd, read, command, getopts, alias, unalias, umask, wait, jobs, and others |
| Execution control | PATH lookup, exit status, trap, signals, set options, errexit exceptions, job control |
| Invocation | Files, standard input, `-c`, `-s`, `-i`, positional arguments, ENV, interactive/non-interactive differences |
| Execution environment | Locales, patterns, terminal conditions, resource limits, implementation-defined behavior |

Issue 8 features such as `pipefail` and dollar-single-quotes must be checked in the matrix. The feature set of an older sh implementation is not the scope definition.

zsh-style `[[ ... ]]` and arrays are also mandatory. Ordinary scalar expansion remains POSIX-based; additional syntax follows zsh semantics.

## Extension boundaries

- Standard syntax and semantics are the default, without requiring a compatibility mode.
- Extensions such as `bosh-env` are additional commands; they do not replace standard `env` or `export` semantics or output.
- Provenance is observational metadata. It must not alter values, scope, readonly behavior, exit status, or subshell isolation.
- Personal interactive configuration and automatic direnv integration must not leak into non-interactive execution. Required standard startup behavior still applies.
- Planned automatic direnv synchronization runs before the prompt in explicitly enabled interactive sessions. It does not alter `cd` or list evaluation; synchronization within one input requires an explicit command.
- Scripts are not silently delegated to Bash to interpret Bash-specific syntax. Invoke Bash explicitly when needed.

## Verification

The clause matrix must record the normative reference, mandatory/optional status, implementation state, test ID, environment conditions, and known differences. Expected behavior comes from the standard; versioned dash and Bash POSIX-mode comparisons provide supporting evidence.

Do not reject behavior merely because it differs from one shell where the standard leaves behavior unspecified, undefined, or implementation-defined. Document bosh's implementation-defined choices and distinguish environmental failures from implementation defects.

Compare stdout, stderr, exit status, side effects, and parent/child environments. Test interactive behavior through a PTY and non-interactive behavior through files, stdin, and `-c`. Verify that enabling provenance does not change standard behavior.

Development versions may publish unsupported items, but must not claim completed POSIX compatibility while mandatory items remain. Check licenses and target versions before adopting external suites; passing them alone does not establish conformance.

## Normative references

- [POSIX.1-2024 Shell Command Language](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap02.html)
- [POSIX.1-2024 sh](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/sh.html)
- [The Open Group specification overview](https://www.unix.org/overview.html)

Attempts to retrieve the normative text through the web tool failed during initial research. T01 must obtain the original text and complete detailed clause verification. The categories above are not a verified exhaustive checklist.
