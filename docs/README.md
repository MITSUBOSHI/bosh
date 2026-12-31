# bosh documentation

bosh aims to be a POSIX-compatible shell for daily terminal use that can explain and manage the origin of the working environment.

These documents describe the design and implementation plan as of 2026-12-30. A development version runs on Rust 1.101.0, but the overall requirements are not yet satisfied. Requirements, proposed mechanisms, and verified behavior are distinguished throughout. All project design documents, plans, and decision records are maintained in English.

See the [implementation status](implementation-status.md) for verified behavior and limitations, and the [project README](../README.md) for build and usage instructions.

## Reading order

1. [Design](design.md): goals, shell responsibilities, architecture, state model, and open decisions.
2. [Environment and direnv integration](environment.md): provenance, history, and related file inspection.
3. [Implementation plan](tasks/plan.md): dependencies, tasks, acceptance criteria, and validation.
4. [Progress checklist](tasks/todo.md): completion tracking.
5. [Environment provenance decision](decisions/0001-environment-provenance.md): why provenance belongs in the core state model.
6. [POSIX compatibility](posix.md): baseline, scope, extension boundaries, and verification.
7. [POSIX requirement decision](decisions/0002-posix-compatibility.md): mandatory compatibility and implementation approach.
8. [Security policy](security.md): trust boundaries, protections, and dependency checks.
9. [Rust and zsh extension decision](decisions/0003-rust-zsh-security.md): additional mandatory requirements.

10. [Plugins and hooks](plugins.md): explicit local loading, interactive callbacks, lifecycle, and trust boundaries.

11. [Linux distribution](distribution.md): Debian/Ubuntu and Arch packaging, names, CI, and release prerequisites.
12. [Linux packaging decision](decisions/0004-linux-packaging.md): shared payload and explicit publication boundaries.

13. [Licensing policy requirements](licensing-policy.md): adopted MIT-derived use restrictions, metadata, distribution implications, and historical drafts.

14. [License draft and review matrix](licensing/review.md): superseded commercial-productization proposal, retained as never-adopted history.

Design documents include proposals that have not been implemented. Consult the implementation status for currently available behavior.

- [Interactive editor, shared history, and prompts](interactive.md): native widgets and key bindings, private opt-in persistence, safe prompt themes, and validation.

- [Command-scoped credentials](credentials.md): API key source references, command wrappers and 1Password delegation.

- [Login-shell startup](login.md): -l/--login, login invocation names, fixed profiles and rescue mode.
