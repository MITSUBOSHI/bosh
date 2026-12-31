# bosh implementation plan

Created: 2026-12-30. Status: implementation in progress; overall acceptance criteria are not yet met.

## Approach

Implement the [design](../design.md), [POSIX policy](../posix.md), and [environment design](../environment.md) in Rust 1.101.0, initially on Linux. Targets below are logical modules. Build with `cargo build --release --locked`; validate with `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `python3 scripts/test_pty.py`. See the [implementation status](../implementation-status.md) for current coverage.

Each task must be independently verifiable. Split tasks that require multiple sessions when starting them. Every implementation change includes documentation and relevant validation. Use the environment store from the initial execution core onward.

## Dependencies

```text
T01 Foundation -> T02 direnv feasibility
T01 -> T03 Execution -> T04 Environment explanation -> T05 Configuration
T03 -> T06 Terminal control -> T07 Pipelines -> T08 Command syntax
T06 + T08 -> T09 Job control
T06 -> T10 Editing -> T11 History/completion
T02 + T04 + T06 + T08 -> T12 direnv differences
T02 + T12 -> T13 File tracing -> T14 File inspection/editing
T08 -> T16 Expansion -> T17 Control structures -> T18 Built-ins -> T19 Invocation
T05 + T09 + T11 + T14 + T19 -> T20 POSIX verification
T04 + T08 -> T21 zsh extensions
T20 + T21 -> T22 Hardening/validation -> T15 Daily-use evaluation
```

Investigate major uncertainty in T02 first. T03–T05 establish an explainable environment, T06–T11 add interactive operations, and subsequent work integrates direnv. T16–T19 complete the standard language before T20 conformance checks and T15 daily-use evaluation. IDs are stable references, not execution order. Record reasons for dependency changes.

## Tasks

### T01: Establish implementation and validation foundations

Dependencies: none. Size: small. Targets: design, build configuration, test infrastructure.

- [ ] Choose and justify the OS, language, and line-editing dependency.
- [ ] Obtain POSIX.1-2024 normative text and create a clause matrix for the language, sh, and relevant utilities, including implementation-defined choices.
- [ ] Define build, unit-test, and PTY-test commands.

Validation: build and run a minimal executable and verify PTY I/O. Distinguish mandatory and optional requirements and assign every mandatory item to an implementation task.

### T02: Demonstrate direnv differences and load-path observation

Dependencies: T01. Size: medium. Targets: isolated fixtures, integration prototype, findings.

- [ ] Record supported versions and verify JSON additions, changes, empty values, removals, and failure output.
- [ ] Observe `.envrc -> dotenv .env` and additional loads without changing normal behavior.
- [ ] Document coverage and alternatives for files, variable attribution, and line numbers separately.

Validation: compare authorized/unauthorized configurations, multiple files, missing optional files, direct source, partial failure, and same-value assignments. Environment results and side-effect counts must match ordinary direnv. If tracing is infeasible, revise T13 and explicitly mark the unmet requirement.

### Checkpoint A: Evidence supports the approach

Compatibility scope and implementation foundations are defined; observable direnv coverage is demonstrated by a prototype. Do not mark infeasible requirements complete.

### T03: Execute commands and return control

Dependencies: T01. Size: medium. Targets: minimal parser, evaluator, environment store.

- [ ] Parse commands, arguments, quoting, and escaping; execute through PATH or explicit paths.
- [ ] Import inherited state and support cd, pwd, exit, and exit status.
- [ ] Distinguish missing commands, non-executable files, and launch failures; return to input where appropriate.

Validation: helper programs expose arguments, environment, and directory, including empty/space-containing arguments. Check for unreaped children.

### T04: Change and explain the environment

Dependencies: T03. Size: medium. Targets: environment store, change events, built-ins.

- [ ] Implement variables, export, unset, and command-local environments, distinguishing unset and empty values. Attribute-only declarations, sequential assignment evaluation, and temporary-state restoration after failure are implemented. Redirection ordering and special-built-in details remain.
- [ ] Explain inheritance, user changes, and change order through explain/history operations.
- [ ] Implement redaction, bounded history, and assignment lifetime rules for each command category.

Validation: test state transitions and child exports. Test secrets must not appear in explanation output or diagnostics.

### T05: Load startup configuration and manage persistent settings

Dependencies: T04. Size: medium. Targets: loader, editing, provenance.

- [ ] Define format, load order, and precedence relative to session settings.
- [ ] Record files and positions; support explicit persistent changes and removal.
- [ ] Preserve existing configuration on invalid syntax, concurrent edits, or save failure.

Validation: use temporary HOME/XDG settings and verify values and provenance after restart without modifying personal configuration.

### Checkpoint B: Minimal execution and environment explanation

Run external programs and explain configuration, user overrides, and child inheritance. Review that value and provenance updates cannot drift apart.

### T06: Control foreground processes and terminals safely

Dependencies: T03. Size: medium. Targets: process groups, signals, terminal management.

- [ ] Interrupt foreground work with Ctrl-C while allowing subsequent input.
- [ ] Transfer terminal ownership to interactive programs and recover ownership and terminal state afterward.
- [ ] Handle input-time Ctrl-C, EOF, and abnormal child termination.

Validation: PTY checks for signals and terminal state, plus real-terminal vim/less/ssh checks. Use available test endpoints for external connections.

### T07: Connect pipelines and redirections

Dependencies: T06. Size: medium. Targets: pipeline execution, descriptor management.

- [ ] Run multi-stage pipelines concurrently and connect input/output/append/stderr.
- [ ] Implement `2>&1`, ordering, and closure of unused descriptors.
- [ ] Reap every child after early exit, launch failure, or interruption.

Validation: detect deadlocks with output exceeding pipe capacity and early consumer exit. Verify destinations change correctly with redirection order.

### T08: Provide everyday command syntax

Dependencies: T07. Size: medium. Targets: parser, expansion, evaluation order.

- [ ] Implement `;`, `&&`, `||`, and expansions selected in T01.
- [ ] Continue incomplete interactive input and clearly reject unsupported syntax.
- [ ] Implement POSIX alias expansion; complete functions/control structures in T17.

Validation: derive input, argument, and status tests from the matrix. Use normative expectations and supporting reference-shell comparisons.

### Checkpoint C: Interrupt everyday commands and continue

Complete Git, build, pipeline, and editor workflows with healthy terminal and child state after interruption or failure.

### T09: Suspend and resume jobs

Dependencies: T06, T08. Size: medium. Targets: job table, jobs/fg/bg, shutdown.

- [ ] Provide `&`, Ctrl-Z, jobs, fg, and bg.
- [ ] Treat whole pipelines as jobs and report asynchronous completion.
- [ ] Define shutdown behavior with running or stopped jobs.

Validation: PTY sequence stop -> bg -> fg -> interrupt, checking terminal ownership and child reaping.

### T10: Provide line editing and paste handling

Dependencies: T06. Size: medium. Targets: input UI, prompt.

- [ ] Support cursor movement, deletion, and multiline input.
- [ ] Preserve cursor placement for Japanese text, combining characters, and resizing.
- [ ] Support bracketed paste where available; multiline pastes alone must not execute immediately.

Validation: PTY and everyday-terminal input/paste/resize checks. Document unsupported-terminal limitations.

### T11: Provide history and basic completion

Dependencies: T10. Size: medium. Targets: persistence, search, completion.

- [x] Save/search bounded history across concurrent sessions using locking and atomic replacement.
- [ ] Complete commands and paths, correctly inserting candidates containing spaces or quotes.
- [x] Provide leading-space history exclusion, persistence off, and active-store clear.

Validation: temporary history across restarts and concurrent sessions; completed text must execute with intended arguments.

### Checkpoint D: Interactive operations support daily work

Job control, editing, history, and completion support repeated everyday commands.

### T12: Apply direnv environment differences

Dependencies: T02, T04, T06, T08. Size: medium. Targets: adapter, synchronization points, environment store.

- [ ] Retrieve and atomically apply differences, including internal state, before enabled interactive prompts or through explicit synchronization.
- [ ] Handle rejection, invalid output, missing direnv, and interruption without partial application or automatic authorization.
- [ ] Preserve prior status during automatic sync; never auto-sync non-interactively. Explicit sync reports failures through status.

Validation: compare A -> B -> outside, manual overrides, empty values, and removals against an officially supported direnv shell. Exercise failure, slow evaluation, and Ctrl-C. Separately test explicit `cd project && bosh-env sync-direnv && command` and ordinary cd.

### T13: Record direnv load paths

Dependencies: T02, T12. Size: medium. Targets: optional helper, events, path display.

- [ ] Record `.envrc -> .env` and additional loads using the mechanism established in T02.
- [ ] Associate paths and differences per evaluation without mixing sessions or stale results.
- [ ] Distinguish observed loads, variable provenance, and unknown information.

Validation: nested/multiple files, failure, unobserved direct source, watch-only files, and same-value assignments. Integration must preserve results and side-effect counts.

### T14: Inspect and edit direnv-related files

Dependencies: T13. Size: medium. Targets: file listing/display/editor launch, PATH explanation.

- [ ] Open observed files and paths from a list and inspect contents without execution.
- [ ] Follow ordinary direnv authorization/reload after edits; identify modified or deleted files.
- [ ] Preserve PATH order and distinguish observed element operations from whole-value replacement.

Validation: names containing spaces, deletion, unreadable files, symlinks, and post-load changes. Viewing/editing alone must not execute or authorize configuration.

### Checkpoint E: Explain environment origins and inspect files

Meet the environment design's acceptance scenarios. Difference display alone is insufficient: supported `.envrc` and `.env` files must be inspectable.

### T16: Complete POSIX expansion

Dependencies: T08. Size: split by expansion type when starting. Targets: lexer, expansion, patterns.

- [ ] Complete parameters, positional/special parameters, quoted `$@`, IFS, and empty values.
- [ ] Apply command substitution, arithmetic, tilde, pathname expansion, and quote removal in the required order.
- [ ] Complete Issue 8 quoting, locale behavior, and here-document expansion against the matrix.

Validation: byte-level argument checks and clause-based tests for trailing newlines, unset variables, empty arguments, and ordering.

### T17: Complete control structures and functions

Dependencies: T16. Size: split by structure. Targets: parser, evaluator, execution environment.

- [ ] Implement if/case/for/while/until, groups, and subshells.
- [ ] Implement function definition/calls, positional-argument restoration, break/continue/return.
- [ ] Meet nesting, multiple here-document, and syntax-error rules.

Validation: nested loops/functions, subshell isolation, arguments and exit status around function calls.

### T18: Complete built-ins and runtime semantics

Dependencies: T17. Size: split by built-in group. Targets: built-ins, state, errors.

- [ ] Implement all special built-ins and related utilities assigned in T01.
- [ ] Complete trap, standard set options, errexit exceptions, pipefail, readonly, and prefix-assignment rules.
- [ ] Handle command lookup, exec, redirection errors, and interactive/non-interactive differences for special-built-in errors.

Validation: compare prefix assignments across special built-ins, functions, and external commands. Determine continuation/termination from the standard. Provenance must not alter results.

### T19: Complete sh invocation

Dependencies: T18, T05. Size: medium. Targets: arguments, input, initialization.

- [ ] Support files, stdin, `-c`, `-s`, `-i`, and standard argument/option processing.
- [ ] Complete `$0`, positional arguments, ENV, interactive detection, and applicable startup rules.
- [ ] Exclude interactive settings and automatic direnv from non-interactive execution.

Validation: run the same standard script through each input route; compare output, status, and environment under controlled HOME, ENV, and locale.

### T20: Verify mandatory POSIX requirements

Dependencies: T05, T09, T11, T14, T19. Size: split by clause group. Targets: conformance tests, matrix, specification records.

- [ ] Record results for every mandatory clause and resolve failures.
- [ ] Judge differences against the standard as well as versioned reference shells.
- [ ] Distinguish implementation-defined, unspecified, optional, and OS-dependent behavior; verify extensions preserve standard semantics.

Validation: unit, script, and PTY tests on target operating systems. Record standard edition, environment, and adopted suites. Do not describe passing tests as certification.

### Checkpoint F: POSIX compatibility

Complete standard language and sh invocation support with no unmet mandatory matrix items. Verify standard scripts through bosh's own evaluator before daily-use acceptance.

### T15: Evaluate everyday terminal use

Dependencies: T22. Size: medium. Targets: integration tests, usage instructions, limitations.

- [ ] Complete project navigation -> Git -> build -> pipeline -> editor -> interruption -> environment inspection.
- [ ] Measure startup/prompt latency and establish daily-use thresholds.
- [ ] Document child-shell use, terminal setup, rollback to the previous shell, and known incompatibilities.

Validation: build, functional, and PTY tests on supported systems plus recorded manual results. Automatic login-shell changes are outside this task.

### T21: Complete zsh-style conditions and arrays

Dependencies: T04, T08. Targets: syntax, expansion, conditions, array values.

- [ ] Map indices, slices, associative arrays, and expansion against zsh defaults.
- [ ] Match `[[ ... ]]` operators, quoting, short-circuiting, and regex capture state.
- [ ] Verify ordinary POSIX scripts retain their semantics.

Validation: comparisons with a fixed `zsh -f` version. Track basic implemented behavior separately from remaining extensions.

### T22: Validate defensive behavior and failures

Dependencies: T20, T21. Targets: configuration, history, diagnostics, processes, dependencies.

- [ ] Exercise [security boundaries](../security.md) with failure tests.
- [ ] Implement safe persistence, startup behavior, and explicit history saving.
- [ ] Complete dependency audits, PTY tests, conformance tests, and review.

Validation: secret non-recording, paste handling, unauthorized configuration, write failures, nesting bounds, and descriptor restoration. Remaining required protections prevent daily-use completion.

### T23: Provide bosh plugins and interactive hooks

Dependencies: T04, T08, T10. Targets: plugin loader, hook registry, interactive dispatch, documentation.

- [x] Define the v1 contract, trust boundary, and distinction from arbitrary zsh plugin compatibility.
- [x] Load explicit local regular files with bounded reads, whole-file parsing, duplicate suppression, and cycle detection.
- [x] Provide listing and ordered precmd/preexec function registration/removal; preserve caller status and positional arguments.
- [x] Verify success/failure/retry, unsupported files, non-interactive isolation, and real PTY dispatch.
- [x] Provide an English authoring guide and runnable example.

Validation: Rust integration/unit tests and `python3 scripts/test_plugins_pty.py`. This initial API excludes automatic startup activation, dependency resolution, unloading, ZLE widgets, and compdef; these require separate designs.

### T24: Prepare Debian/Ubuntu and Arch distribution

Dependencies: T15 for a stable release; experimental package builds may precede it.

- [x] Define non-conflicting package/command names and a shared staged layout.
- [x] Generate Debian binary packages with computed runtime dependencies.
- [x] Generate checksummed Arch source archives and PKGBUILD metadata.
- [x] Validate build, install, same-version reinstall, plugin example, removal, and unchanged shell configuration in containers.
- [x] Add CI package jobs and document local installation.
- [x] Adopt the owner-selected MIT-derived use-restricted license and include it with a custom LicenseRef in packages.
- [ ] Complete professional license/dependency review before a stable public release.
- [ ] Validate different-version upgrades and additional architectures.
- [ ] Publish versioned release artifacts, configure a signed HTTPS APT repository, and submit an AUR recipe through an authorized account.

No automatic login-shell change or remote registry publication is included in package construction.

## Principal risks

| Risk | Response |
|---|---|
| Standard direnv API cannot expose provenance | Investigate in T02; establish helper coverage and limits |
| Pipelines/jobs deadlock or damage terminal state | PTY, large-output, and early-exit tests |
| Values leak into history or diagnostics | Default redaction, in-memory boundaries, secret-output tests |
| Partial support is mistaken for POSIX conformance | Publish matrix and gaps; require mandatory coverage for completion |
| Current file contents differ from historical provenance | Distinguish observed versions from current files |

## Completion criteria

Meet T01–T24 acceptance criteria and all checkpoints, with no unsupported mandatory POSIX items. Document extension limits, implementation-defined choices, and runtime conditions. Record actual verification results here and in the [checklist](todo.md).

## Credential integrations

- [x] Design command-scoped references and explicit trust boundaries.
- [x] Implement private text/JSON/literal-dotenv mappings, source inspection and function wrappers.
- [x] Delegate 1Password references to its official CLI; validate with synthetic providers.
- [ ] Validate real provider authentication and native macOS terminal flows.
- [ ] Design LastPass and encrypted-file adapters without generic shell-command providers.
- [ ] Design SSH agent selection and server-supported OTP flows.
- [ ] Review restricted provider permissions separately from trusted shell plugins.
