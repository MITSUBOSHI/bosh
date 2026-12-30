# Environment management and direnv integration

Created: 2026-12-30. Status: target design, partially implemented.

This document describes the intended completed behavior. The current development version records variable names and sources, not previous values. Assignment line numbers, persistent configuration management, and automatic synchronization are not implemented. See the [README](../README.md) and [implementation status](implementation-status.md) for available operations and verified scope.

## What users should be able to inspect

- Current values, unset state, and export state.
- Whether a change came from inheritance, startup configuration, user input, or direnv.
- Observed change order, files and line numbers where available, and scope.
- direnv's `.envrc` and nested `.env` or other files actually loaded.
- File viewing/editing, session changes, and explicit persistent changes to bosh-managed settings.

Inspection must not rerun configuration. Since values may contain secrets, explanation/history/difference interfaces redact them by default and require explicit disclosure. This must not alter environments passed to external programs or POSIX `set`, `export -p`, and evaluation semantics. Redaction is limited to bosh-specific interfaces.

## Proposed interface

The working built-in name is `bosh-env`, avoiding a collision with external `env`. The final interface may evolve.

```text
bosh> bosh-env explain DATABASE_URL
Value: ********
Exported: yes
Source: direnv
Scope: ~/projects/myapp
Observed load path:
  ~/projects/myapp/.envrc
    -> ~/projects/myapp/.env
Assignment line: not tracked
```

This is a design example, not an exact transcript of current output. Show a path only when observed. Loading a file and assigning a particular variable are separate facts. When unavailable, report the source as direnv and the load path as untracked.

| Operation | Purpose |
|---|---|
| `bosh-env list` | List names, export state, and sources |
| `bosh-env explain NAME` | Explain current state and provenance |
| `bosh-env history NAME` | Show recorded session changes |
| `bosh-env files` | List observed related files |
| `bosh-env show-file ID` | Display contents without execution; explicitly exposes file values |
| `bosh-env edit-file ID` | Open a recorded path in an editor |
| Planned `bosh-env set/unset` | Change a selected scope; persistence must be explicit |

Distinguish the file observed during loading from its current on-disk contents. Do not claim that current line numbers establish historical provenance after a file was modified or deleted.

## Target data model

| Data | Fields |
|---|---|
| Current variable | Name, value or unset state, export attribute, last event ID |
| Change event | Order, time, add/change/remove/attribute operation, before/after state, source, scope |
| Source | Inherited/bosh configuration/user input/direnv, file, optional line, observation precision |
| Load event | Parent load ID, file, execution order, success/failure, observed version information |
| Scope | Session, one command, or a direnv-managed project |

Keep unset and empty values distinct. Follow standard readonly and subshell rules. Prefix assignments have different lifetimes for external commands, special built-ins, and functions; do not restore them indiscriminately. Record same-value assignments when observed by bosh, but do not reconstruct intermediate assignments from direnv's final difference. Distinguish shell variables from exported environment entries.

Parents normally pass only names and values. Report earlier provenance as unknown. Child changes do not automatically propagate to the parent.

Any future value-bearing history must initially remain bounded and in memory, with truncation disclosed. The current implementation stores no historical values. Do not send values to diagnostics or crash reports. Command history also needs exclusion, suspension, and deletion controls because input may contain secrets.

## Configuration and editing

A declarative format is the first candidate for bosh-managed persistent settings; the format is undecided. Implement POSIX startup rules, ENV, and `.` separately rather than replacing them with custom configuration. Do not load custom personal settings automatically in non-interactive execution. Record sources during loading; validate syntax, detect conflicts, and save edits atomically.

Do not infer and rewrite dynamic scripts or direnv files from their resulting values. Open them in an editor and use the ordinary reload path. Opening a file and authorizing its execution are separate operations.

Record element-level PATH additions/removals only when bosh performed those operations. Do not infer per-element origins from inherited PATH values or whole-value replacements. Preserve order, duplicates, and empty elements.

## Official direnv interface

Use `direnv export json` to obtain environment differences. direnv evaluates `.envrc`; bosh imports structured results rather than evaluating a Bash hook string.

`dotenv` loads `.env`, and `source_env` and related functions load additional configuration. `watch_file` registers a watch; that alone does not prove a file was loaded or assigned a variable.

References checked on 2026-12-30:

- [direnv hooks](https://direnv.net/docs/hook.html)
- [direnv command manual](https://direnv.net/man/direnv.1.html)
- [direnv standard library](https://direnv.net/man/direnv-stdlib.1.html)

## Integration stages

### 1. Apply environment differences correctly

Planned automatic synchronization is limited to explicitly enabled interactive sessions before a prompt. Do not run it automatically for scripts or `-c`, or change `cd` and `&&` semantics. For synchronization within one input, use `cd project && bosh-env sync-direnv && command`. Explicit synchronization reports success or failure through exit status.

Pass the current directory and environment to direnv. Validate JSON assignment/removal representations for supported versions and apply the entire result atomically. Round-trip required direnv internal state without interpreting it independently. Unloading follows direnv's returned difference, not a separate bosh snapshot-restoration algorithm.

Failure, rejection, interruption, or invalid output must not cause partial application. Make failure and the retained environment clear. A future pre-prompt hook must preserve the preceding command's status; explicit synchronization follows normal `&&`/`||` rules. Timeouts and Ctrl-C should return control to input.

Leave authorization to direnv and never invoke `direnv allow` automatically. Do not use `direnv edit` indiscriminately because it has authorization-related behavior; a normal editor launch is separate.

### 2. Observe actual load paths

An environment difference alone cannot reveal arbitrary `.envrc` load paths or assignment lines. Establish feasibility before promising coverage.

The preferred approach is an explicitly enabled direnv helper that reports metadata for supported `dotenv`/`source_env` loading operations while preserving their behavior. Transfer filenames and relationships separately from values. Do not modify global direnv settings without authorization. The current helper provides explicit `bosh_dotenv` and `bosh_source_env` wrappers rather than intercepting all native calls.

Do not promise complete tracing of arbitrary Bash, direct `source`, custom functions, or external value generation. Watch lists, static analysis, and log text do not prove a successful load. Even file-level observations do not identify a variable's origin if nested loads may have contributed.

The target model associates paths and applied differences with an evaluation ID to avoid mixing stale evaluations or sessions. Without a helper, basic integration continues and unobserved provenance remains marked as unknown.

Related-file inspection is an explicit requirement. Difference display alone does not complete it. If feasibility testing limits the supported load forms, document those limits and revise the plan.

## Acceptance scenarios

1. Explain inheritance, startup configuration, and user overrides in order.
2. Distinguish empty values, removal, export changes, and command-local settings.
3. For supported `.envrc`/dotenv loading, inspect differences and view/edit observed files.
4. Avoid false attribution for multiple/nested files, missing optional files, partial failures, and same-value assignments.
5. Match direnv behavior when moving from project A to B and outside, including manual overrides.
6. Never execute unauthorized `.envrc` files or execute code merely to inspect it.
7. Keep test secrets out of explanation output, diagnostics, and unintended persistent history.
