# Secure by design, simple by choice

Date: 2026-12-31. Status: initial hardening implemented; not security certification.

## Product contract

bosh is a small, security-focused shell. Its primary promise is understandable, explicit trust boundaries; environment provenance supports that promise rather than defining the entire product. Prefer removing an implicit execution path to adding another warning or configuration switch. Security-sensitive features require an abuse-case test and documented trust boundaries before release.

POSIX compatibility remains mandatory. Ordinary commands, `.`, scripts and any future POSIX `eval` execute user-authorized code with normal shell semantics. Do not silently rewrite PATH or remove valid shell operations and call the result POSIX-compatible. Keep convenience features separate from the execution semantics. Never market bosh as a sandbox for untrusted scripts.

## Threat model

Assets: user credentials, files, terminal integrity, environment state, and command history. Relevant adversarial inputs include inherited environment values, downloaded repositories, filenames, Git metadata, permissively writable plugins, direnv output, and compromised dependencies.

| Boundary | Required property | Implementation / verification |
| --- | --- | --- |
| Inherited environment → interpreter | Values never implicitly become shell code | No function import or implicit startup activation; expansion/startup regression tests |
| Repository → prompt | Rendering never starts a repository-controlled helper | Read bounded regular Git HEAD metadata; ignore PATH helpers and Git environment overrides; PTY marker test |
| Plugin → current shell | Explicit opt-in and non-shared write permissions | Open descriptor checked for regular file, current-user/root ownership, no group/world write; final canonical component O_NOFOLLOW; bounded parse before execution |
| Observed file → terminal | No execution and no FIFO/device wait | Nonblocking open, opened-descriptor regular-file check, pre/post-read 1 MiB bounds, escaped display |
| Diagnostics/prompt → terminal | External text cannot become terminal control sequences | Shared escaping for C0/C1 and bidi controls; normal command output is not rewritten |
| direnv → environment | Authorization stays with direnv; updates are atomic | Explicit synchronization, complete diff validation, no implicit allow, bounded helper execution |
| History → filesystem | Opt-in, private, no unsafe-file overwrite | Existing ownership/mode/link/locking checks and concurrent-session tests |
| Dependencies → build/runtime | Known advisories block required CI | Pinned Cargo.lock; cargo-audit with warnings denied, database revision recorded; periodic owner-approved CI |

## Git prompt design

Read at most 64 ancestors and at most 4096 bytes for each metadata file. Support normal repositories, relative/absolute gitdir worktree files, unborn branches and detached HEAD. Reject symlink HEAD/gitdir files, non-regular files, malformed/oversized metadata and non-UTF-8 input. Preserve display escaping and the existing prompt token bounds. Do not run Git, its hooks, filters, configuration, or PATH-resolved binaries. This reduces attack surface; it does not fix vulnerabilities in Git commands the user deliberately executes.

Bare repositories and GIT_DIR/GIT_WORK_TREE overrides are intentionally not interpreted for this convenience display. Only final metadata-file symlinks are rejected: directory components and gitdir target directories may resolve through symlinks. These path reads are not a filesystem isolation boundary. Network or hostile FUSE filesystem operations are not guaranteed to finish within a deadline. No external-process timeout is needed now because rendering starts no child process.

## Compatibility and limits

Plugin permissions are a deliberate tightening of the bosh-specific API; explicitly invoking an ordinary script is still permitted. Reject insecure plugin files without chmod/chown or automatic repair. Ownership is necessary, not evidence that a plugin's contents are benign. Same-user and root attackers, trusted ancestor replacement, extended filesystem policies, and deliberate plugin/configuration side effects are outside this protection.

bosh's POSIX implementation and zsh extensions remain incomplete. Global script/input/command-substitution memory budgets, full process-tree containment, persistent fuzzing, sanitizer runs for unsafe/FFI boundaries, non-UTF-8 semantics, and independent review remain work before a stable security claim. Limit expensive convenience features separately from unrestricted user commands. Do not claim that Rust, a zero-advisory result, or these tests eliminate vulnerabilities.

## Release gates and maintenance

Each change to startup, expansion, process execution, plugin loading, history or terminal rendering must update the threat model and abuse-case tests. Required CI must run the same tests on debug/release binaries and on the supported native platforms. Dependency changes require locked-version review and an advisory check; do not auto-ignore findings. GitHub Actions remain owner-approved, including the weekly advisory rerun. No automation approves its own deployment.

Use new release versions for fixes; never overwrite previously distributed binaries. Publish known limitations and the exact tested platforms. Enable private GitHub vulnerability reporting, document triage and request minimal non-sensitive reproductions. Treat newly reported issues as best-effort priority work, not a guaranteed response SLA.

## Source-informed lessons

- [Git's June 2025 security release](https://github.blog/open-source/git/git-security-vulnerabilities-announced-6/) describes repository/configuration/path handling bugs. The lesson here is to avoid invoking external tooling merely to render a prompt; this is not a claim that rev-parse is affected by those specific CVEs.
- [Git advisory GHSA-vp2w-7xxj-jvxr](https://github.com/git/git/security/advisories/GHSA-vp2w-7xxj-jvxr) reinforces that obtained repositories are untrusted input. Users still need patched external tools.
- [Shellshock security note](https://docs.openstack.org/security-notes/OSSN-0030.html) is a historical, not recent, example of environment data crossing into automatic execution.
- [RustSec](https://rustsec.org/) supplies the advisory database; audits cover known dependency advisories, not application correctness or future vulnerabilities.
