# Core regression coverage

The required `Rust checks` job checks formatting and Clippy, runs Rust tests in debug and release profiles, and exercises both binaries through the behavioral and PTY suites. A candidate release binary also runs the ten native dotfiles session tests from a pinned configuration revision. Debian and Arch packaging jobs run debug/release Rust tests and the release behavioral suites inside their distributions before packaging and installation checks.

| Contract | Regression coverage |
| --- | --- |
| Parsing, expansion, zsh-style extensions, environment provenance, plugins, history and prompt logic | Rust unit/integration tests, including existing zsh differential cases; successful output helpers also reject unexpected stderr |
| Quoting, empty/unset values, positional parameters, globbing, scope, functions and sourced-file return/exit | `tests/fixtures/core-cases.json` via `scripts/test_core.py` |
| Loops, short-circuiting, errexit, status propagation and external execution failures | Same explicit behavioral corpus |
| Large pipelines/substitutions, early pipe consumer exit, background wait, redirection ordering and failed redirection side effects | Same corpus, checking status, stdout, stderr presence/absence and file artifacts |
| Ctrl-C/Z, foreground/background jobs, terminal recovery after errors, paste and continuation | `scripts/test_pty.py` and `scripts/test_plugins_pty.py` |
| Widgets without implicit execution, concurrent private history, prompt escaping/status/Git metadata | `scripts/test_interactive_pty.py` |
| Credential source privacy, literal parsing, argument forwarding, inheritance, provider failures, inspection and rotation | `scripts/test_credentials.py`; interactive launcher input/signals in `scripts/test_pty.py` |
| Login flags/argv[0], profile ordering, rescue mode, stdin isolation and real login PTY | `scripts/test_login.py` |
| Real configuration startup, paths, tmux and authorized/unauthorized direnv | Pinned dotfiles `tests/test_bosh.py`, disposable HOME |
| Package contents and installation/removal | `scripts/test_packaging.py`, Debian/Arch container jobs, Ubuntu Debian-package verification |

The initial corpus contains 31 cases. Every case checks both bosh and Bash POSIX mode against explicit expected results; passing by matching an equally incorrect result is insufficient. Diagnostic wording is shell-specific, so expected failures check status and nonempty stderr rather than identical wording. The Linux-only oversized-argument case is explicitly marked; macOS runs the other 30 cases. Each child has a five-second deadline and bounded output files; process-session cleanup includes separate pipeline process groups. Entire behavioral suites and Rust test commands also have deadlines. Empty or duplicate-name corpora fail validation.

The corpus found a real control-flow regression: `return` in a sourced file escaped into its caller, including a containing function. The fix consumes only sourced-file `return`, preserves its status, resumes the caller, and still propagates `exit`. Dedicated cases cover all three boundaries.

`scripts/test_security.py` exercises startup/environment non-execution, plugin permissions, diagnostic controls and nonblocking observed-file display on both build profiles. Git prompt PTY tests reject any PATH-helper execution; metadata unit tests cover worktrees, detached HEAD and unsafe/oversized input. Rust checks also run cargo-audit with warnings denied; weekly reruns remain owner-approved.

## Local validation

Use the toolchain in `rust-toolchain.toml`. On Linux, install Bash, zsh, direnv, Python 3 and standard Unix utilities, then run:

```sh
cargo fetch --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
timeout 120s cargo test --locked
timeout 120s cargo test --release --locked
cargo build --release --locked
sh scripts/check-behavior.sh "$PWD/target/debug/bosh"
sh scripts/check-behavior.sh "$PWD/target/release/bosh"
python3 scripts/test_packaging.py
```

Fetch without a target filter before packaging tests: offline license collection uses the entire locked dependency graph, including platform-specific packages that a native build does not download. CI must work with an initially empty Cargo cache.

The cross-repository check additionally requires tmux and chezmoi; its exact fixture revision and verified tool download are in `.github/workflows/ci.yml`. Update that pin deliberately when the supported dotfiles configuration changes. Dotfiles CI independently tests its configuration against a fixed bosh baseline and current bosh main, so changes on either side can reveal integration drift.

## Limits

Builtin write-error recovery uses a closed stdout descriptor on every supported Unix platform. Linux additionally exercises ENOSPC through /dev/full; macOS does not provide that device. Both cases verify failure status, restored stdout and absence of leaked output or panic diagnostics.

These are representative regression contracts, not full POSIX certification or full zsh compatibility. Known unsupported POSIX areas remain tracked in the implementation documentation. Bash POSIX mode is the current reference, not an independent standards conformance suite. External `printf` remains subject to OS argument-size limits; the corpus checks oversized external arguments explicitly and uses string length to validate large substitutions. This is not equivalent to a shell builtin `printf`.

Native macOS jobs are defined separately and require actual successful execution; cross-compilation is insufficient. Coverage does not establish non-UTF-8 behavior, every optional tool/plugin combination, long-duration interactive reliability, exhaustive fuzz coverage, or a line-coverage percentage. Native dotfiles migration remains a separate PR; testing its pinned fixture does not deploy it to users. GitHub runs require MITSUBOSHI's explicit environment approval. A local pass or an approval-waiting run must not be reported as a completed GitHub CI pass.

## Versioned reference comparisons

Two umask copy/conditional-permission cases require Bash 5.3 or newer as the comparison shell. Debian 12 ships Bash 5.2, which rejects these forms. The runner reports a skipped Bash subtest for those cases on older versions; it still executes bosh against the same explicit expected result. Other cases retain both comparisons. Arch and local Bash 5.3 also exercise the reference side of these cases.
