# bosh design

Created: 2026-12-30. Status: design baseline with a partial implementation.

## Purpose and requirements

bosh is intended to replace the base shell in a personal terminal. Alongside command execution, it should explain and manage how the working environment was established.

Mandatory requirements:

- A custom interactive shell suitable for everyday use.
- POSIX shell compatibility, with POSIX.1-2024 (Issue 8) as the design baseline.
- `[[ ... ]]` and arrays following zsh's default behavior.
- A security-conscious implementation in the latest stable Rust, pinned for reproducibility.
- Inspection and management of environment variable provenance.
- Inspection of direnv's `.envrc` and nested `.env` or other configuration files actually loaded.

Full Bash extension compatibility is not required. See the [POSIX policy](posix.md). Proposed mechanisms and future features below must not be confused with [verified implementation status](implementation-status.md).

## Shell responsibilities

A terminal handles keyboard input and display. A shell interprets input, starts programs, and manages I/O and the working environment.

| Responsibility | Features | Daily-use example |
|---|---|---|
| Execution | PATH lookup, arguments, quoting, escaping, exit status | Pass an argument containing spaces to git |
| Working environment | cd, pwd, variables, export, unset, startup configuration | Pass the correct directory and environment to children |
| I/O | Pipelines, redirection, stderr | Send build output to a file or less |
| Processes and terminals | Signals, child reaping, terminal ownership | Continue after Ctrl-C and use vim |
| Jobs | Background execution, suspension, jobs/fg/bg | Suspend and resume a long-running command |
| Input assistance | Editing, history, completion, prompts | Enter paths containing Japanese text or spaces |
| Environment explanation | Sources, changes, scope, load paths | Identify direnv changes and related files |

`cd` is a built-in because it changes the shell's own state. A child process cannot directly change its parent's directory or environment.

## Lessons from existing shells

Distinguish the historical Bourne shell, the POSIX language, and the `/bin/sh` entry point. POSIX sh support and Bash support are separate goals.

| Family and examples | Characteristics | Implications for bosh |
|---|---|---|
| Small sh implementations: ash, dash | Standard scripting and low overhead | Start with a small execution core |
| Extended sh: Bash, ksh | Compatibility and programming features | Existing scripts are useful, but expansion semantics add complexity |
| Interactive shell: zsh | Completion, history, extensibility | Separate interactive features from language compatibility |
| Independent syntax: fish | Input assistance and useful defaults | Prioritize everyday usability without extensive setup |
| Structured data: Nushell | Typed values in pipelines | Structured pipelines expand the external-program boundary |
| Compatibility plus a new language: Oils | Separate OSH and YSH | Migration paths also increase the specification surface |

fish and Nushell are comparison points, not sh-compatible language implementations.

## Scope

Implement POSIX sh for interactive and non-interactive use on Unix-like systems, starting with Linux and Rust 1.101.0. A development version may be partial, but unmet mandatory compatibility requirements prevent declaring the daily-use version complete. External programs communicate through byte streams. Structured pipelines are outside the initial scope.

The daily-use target includes external execution; standard built-ins, variables, and command-local environments; POSIX grammar, expansion, aliases, control structures, and functions; pipes and redirections; file/stdin/`-c` execution; positional parameters, options, and traps; signals and job control; line editing, opt-in persistent history, search, completion, multiline input, and paste protection; startup configuration and environment provenance; and direnv application, unloading, and file inspection.

Full Bash compatibility, further language features beyond required zsh extensions, advanced completion plugins, structured data, Windows support, and OS-wide login-shell integration are deferred.

bosh interprets standard scripts itself. Scripts requiring Bash can use an explicit interpreter or shebang. Sourcing Bash initialization code into bosh is a separate compatibility question; unsupported syntax must not silently receive a different meaning.

## Architecture

```text
Line editor -> Lexer/parser -> Evaluator -> External programs
                                  |-- Process/job/terminal management
                                  `-- Environment store
                                           ^
                      Built-ins / startup configuration / direnv adapter
                                           |
                                Provenance / history / file inspection
```

Interactive and non-interactive input share the evaluator. Input assistance and direnv hooks are separate extensions. Environment changes and provenance go through the same update boundary rather than reconstructing sources after the fact.

Pipeline processes run concurrently. Unused descriptors are closed and children reaped even after early termination. Foreground jobs receive terminal ownership; bosh recovers it after termination or suspension.

### Module boundaries

| Module | Responsibility | State |
|---|---|---|
| `syntax` | Convert input into tokens and AST without executing commands during parsing | Parser position and depth |
| `expand` | Preserve quoting while expanding, splitting, and globbing | Expansion depth |
| `environment` | Update values, attributes, and provenance together | Variable table and value-free history |
| `shell` / `builtins` | Evaluate AST and select built-ins or external execution | Status, control flow, functions, options |
| `system` / `jobs` | Manage descriptors, process groups, signals, and terminal ownership | Jobs and saved descriptors |
| `direnv` | Validate and apply JSON differences; inspect related files | Load paths and file metadata |
| `terminal` / `main` | Invocation, editing, completion, and input entry points | Interactive input and in-memory history |

Concentrate OS-specific unsafe operations in `system`. The fork-based evaluator assumes a single thread; introducing threads requires redesigning process creation.

### Variable state and attributes

Distinguish absent variables, attribute-only unset variables, empty strings, and nonempty values. Values are represented as `Unset`, `Scalar`, and the zsh extensions `Array` and `Map`. Export and readonly are independent attributes.

- `export X` adds the export attribute without assigning an empty string to an unset X.
- `readonly X` leaves X unset while prohibiting assignment and removal.
- `${X-word}` uses the fallback only when unset; `${X:-word}` also uses it for an empty string.
- Only set, exported scalar values are passed to children.
- `export -p` and `readonly -p` print a bare name when unset and a quoted assignment when set. `set` omits unset entries from its value listing.
- Ordinary lookup returns None for unset values; attribute operations access the variable table entry. Redeclaring an unset readonly variable must not assign a value.

Source metadata describes observed state, not unknown history before inheritance. History stores no secret values, and ordinary `bosh-env` output redacts them. Standard export/set output retains values for compatibility.

### Simple-command evaluation and failures

The evaluator distinguishes assignment words from command words and must implement expansion, redirection, assignment, and execution ordering according to POSIX. Later assignments can see earlier ones. Special built-ins and external commands have different assignment persistence rules. Temporary assignments restore attributes and provenance as well as values.

Implemented behavior: expand ordinary command arguments before applying prefix assignments; then expand and apply assignment right-hand sides sequentially. Save each temporary target once and restore it after expansion, assignment, or command failure. Indexed assignment and append syntax save the whole underlying variable. Redirection ordering and special-built-in details still require conformance work.

Distinguish syntax errors, expansion errors, readonly violations, and execution failures. Do not uniformly convert errors that should terminate a non-interactive shell into ordinary statuses. Extension commands such as file inspection should allow recovery with `||`. Diagnostics must not include expanded secret values.

Saved redirection descriptors must be separate from user descriptors and restored after partial failure. Successful exec replaces the process; exec without arguments retains its redirections. Pipelines run concurrently and release all children and unused descriptors.

### Extension and security boundaries

POSIX is the base language. Added arrays and `[[ ... ]]` follow zsh defaults, with one-based indices, negative indices, quoting, and element boundaries tested independently. Partial support is not full zsh compatibility.

direnv currently runs through explicit synchronization. Validate its entire JSON result before applying changes and leave authorization to direnv. Viewing or editing a file must not execute configuration. Helper-reported paths are supporting metadata, not a complete audit of arbitrary `.envrc` code.

A shell executes arbitrary programs and is not a sandbox. Avoid implicit eval, diagnostics containing secrets, and startup with elevated effective credentials. Bound input size, nesting, and direnv output. Persistent history will require separate rules for permissions and secret input.

## Implementation sequence and acceptance

1. **Variable state:** distinguish unset/empty values, preserve attributes, verify child exports and reusable attribute listings. Implemented with regression tests.
2. **Assignment and expansion:** sequential assignments and temporary-state restoration are implemented. Complete IFS, parameter operators, arithmetic, and remaining ordering rules clause by clause.
3. **Standard invocation and built-ins:** implement invocation options, ENV, alias, trap, getopts, and remaining requirements.
4. **zsh extensions:** expand differential tests for indices, slices, patterns, and regex capture state.
5. **Daily use:** validate terminal restoration and job control with PTYs; add configuration, history, and automatic direnv synchronization.

Add expected-output tests before each implementation change and demonstrate the original failure. Use normative requirements as the baseline and reference shells as supporting evidence. Unspecified behavior must not become mandatory solely because one shell exhibits it.

Basic checks are `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`. Terminal/process changes also require a release build and `python3 scripts/test_pty.py`. Completion requires the POSIX clause matrix and zsh extension acceptance tests, not merely a green partial suite.

## Plugin extension

The [plugin contract](plugins.md) adds explicit local `bosh-plugin load/list` and function-based `bosh-hook add/remove/list`. `plugins` owns canonical-path loading state and ordered callback registrations. `main` dispatches precmd only before fresh prompts and preexec after successful parsing. Standard scripts do not auto-dispatch interactive hooks.

Plugins use bosh syntax and share the current shell environment. The initial API does not promise compatibility with arbitrary zsh plugin code. Loading authorizes execution; failures cannot undo arbitrary shell or external effects. No implicit download, startup discovery, or unloading is provided. This requirement is tracked in T23.

## Transition to daily use

A user must be able to enter a project, use Git, build through a pipeline, open an editor, interrupt work, and continue. Environment sources and direnv-related files must be inspectable, and leaving a directory must unload the environment correctly.

Complete mandatory POSIX implementation and clause-based tests in both interactive and non-interactive modes. Do not describe passing tests as certification.

Start bosh as a child of an existing shell before changing the terminal launch command. Changing the login shell through `chsh` requires separate validation and is never performed automatically during development.

## Open decisions

| Topic | Required decision or evidence |
|---|---|
| Adopted foundation | Rust 1.101.0, libc, serde_json, rustyline; record versions and validation on updates |
| Additional operating systems | Validate process and terminal behavior before adding targets beyond Linux |
| POSIX choices | Document implementation-defined, unspecified, optional, and OS-dependent behavior |
| Configuration format | Divide declarative settings from dynamic initialization |
| Shortcuts | Define input assistance beyond standard aliases and functions |
| direnv provenance | Document supported load mechanisms and feasibility of further tracing |

## References

- [POSIX Shell Command Language, including export, readonly, and set](https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap02.html)
- [Bash manual](https://www.gnu.org/software/bash/manual/bash.html)
- [Debian dash](https://packages.debian.org/stable/shells/dash)
- [ksh93](https://github.com/ksh93/ksh)
- [zsh manual](https://zsh.sourceforge.io/Doc/Release/)
- [fish design](https://fishshell.com/docs/current/design.html)
- [Nushell Book](https://www.nushell.sh/book/)
- [Oils](https://oils.pub/)

The unset-variable model refers to the export/readonly listing rules. Detailed normative verification remains tracked in T01, as described in the POSIX policy.
