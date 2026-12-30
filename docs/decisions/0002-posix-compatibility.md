# ADR-0002: Make POSIX sh compatibility mandatory

Date: 2026-12-30.

Status: requirement accepted by user instruction. POSIX.1-2024 is the design baseline. Implementation is in progress; full conformance verification is incomplete.

## Context and decision

The user explicitly requires POSIX compatibility. This replaces earlier proposals to decide compatibility scope later or defer complete POSIX support. Implement standard behavior in interactive and non-interactive modes. Partial implementations are milestones, not completion of the requirement.

Reject an independent base language, standard behavior available only through a compatibility mode, and wholesale delegation to external sh. bosh interprets standard scripts itself and adds environment provenance as an extension.

## Consequences

Include control structures, expansion, special built-ins, and invocation rules in the plan. Apply standard prefix-assignment and subshell semantics to the environment store. Automatic direnv synchronization belongs before interactive prompts and must not change standard `cd` behavior or command status.

Retain ADR-0001's provenance direction with the additional constraint that observation must not change standard semantics. See the [POSIX policy](../posix.md).
