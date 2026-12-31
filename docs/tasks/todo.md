# Implementation checklist

Status: in progress. Check an item only when its entire acceptance criteria are met. Partially implemented tasks remain unchecked. See the [plan](plan.md) for dependencies and detailed criteria.

- [ ] T01: Implementation and validation foundations
- [ ] T02: direnv differences and load-path feasibility
- [ ] Checkpoint A: Evidence and feasibility
- [ ] T03: External command execution
- [ ] T04: Environment changes and provenance
- [ ] T05: Startup and persistent configuration
- [ ] Checkpoint B: Minimal shell and environment explanation
- [ ] T06: Foreground processes and terminal control
- [ ] T07: Pipelines and redirections
- [ ] T08: Everyday command syntax
- [ ] Checkpoint C: Continue work after interruption
- [ ] T09: Job control
- [ ] T10: Line editing and paste handling
- [ ] T11: History and completion
- [ ] Checkpoint D: Interactive operations
- [ ] T12: direnv difference application
- [ ] T13: direnv load paths
- [ ] T14: Related file inspection and editing
- [ ] Checkpoint E: Environment origins and file inspection
- [ ] T16: POSIX expansion
- [ ] T17: Control structures and functions
- [ ] T18: Built-ins and runtime semantics
- [ ] T19: sh invocation
- [ ] T20: Mandatory POSIX verification
- [ ] Checkpoint F: POSIX compatibility
- [ ] T21: zsh-style conditions and arrays
- [ ] T22: Defensive behavior and failure validation
- [ ] T15: Daily-use evaluation and instructions

- [x] T23: Initial local plugin loading and interactive function hooks

- [ ] T24: Linux distribution (local package generation/validation and custom licensing implemented; release prerequisites pending)

The current ordered compatibility follow-up is tracked in [daily shell gaps](daily-shell-gaps.md).

## Validation record

2026-12-30: Parts of T03, T04, T06–T14, T16–T19, T21, and T22 are implemented. Rust build, unit/integration tests, and PTY tests were run. The latest implementation change passed 44 tests, fmt, Clippy, release build, and PTY checks. See the [implementation status](../implementation-status.md) for exact coverage and limitations. T01's clause matrix, T05's persistent settings, T20's full conformance verification, and T15's daily-use acceptance remain incomplete.
