# Command-scoped credential profiles

Status: implemented on development main after v0.1.1; real-provider authentication unverified. Date: 2026-12-31.

## Contract

Register where a credential lives, not its value. Explicitly invoke a profile to launch a fixed executable with selected environment variables. A shell function can wrap the invocation so ordinary command names remain convenient. No project discovery, directory-change activation, credential cache, global export, or shell evaluation of credential files.

## Interface

`bosh-credential inspect /absolute/profile.json` displays mappings without reading credential sources or invoking providers. `bosh-credential run /absolute/profile.json -- ARG...` executes the profile's absolute command with those arguments. A profile contains version 1, command, an explicit inherit list, and an env mapping. Unknown properties are rejected. Configuration and credential files must be absolute, regular, owned by the current user or root, private (no group/other permissions), and not final symlinks; reads are nonblocking and bounded to 64 KiB. Parent directories and executable installations remain trusted.

The default provider is `files`. Each mapping selects a file and format: `text` (one trailing LF/CRLF removed), `json` (one top-level string key), or `dotenv` (literal KEY=VALUE lines, optional matching single/double quotes, no expansion, escapes, multiline values, export, or inline-comment interpretation). Missing/duplicate dotenv keys and invalid data fail closed. Values are not parsed as commands. All mappings resolve before the executable starts. No credential payload appears in bosh diagnostics.

The `onepassword` provider requires an absolute op executable and exclusively op:// references. Delegate to `op run -- COMMAND ARG...`, preserving its masking and authentication behavior. Reject inherited op:// values to avoid accidental additional reference resolution. No mixed file/1Password profile in this increment. No automatic login or credential export from the Vault.

## Isolation and limits

Fork before reading credential values. The parent shell never inserts them into variables or provenance/history records. The child starts from an empty environment and copies only explicitly exported inherit entries, then overlays mapped variables. Provider or source failure never falls back to an uncredentialed launch. Preserve argument boundaries, exit status, redirects, pipelines, background execution and interactive job control.

The executable, provider and all its descendants are trusted with the supplied values. An allowlist is not a sandbox: HOME, agent sockets and provider sessions can grant additional filesystem/account access. Environment values may be inspected by privileged or same-user processes according to OS policy. No memory-zeroization, core-dump prevention, filesystem deadline, token revocation, prompt-injection containment, or protection from malicious same-user plugins is claimed. Provider output and target output are outside bosh's redaction guarantee. Callers must not put secrets in arguments. Never pass unrelated vault tokens to AI tools.

## Verification and next steps

Use synthetic credentials only. Cover exact argument forwarding, parent environment isolation, live file rotation, literal command-substitution text, malformed data, unsafe permissions, symlinks/FIFOs, size bounds, missing fields, inspect without source access, PATH replacement, provider failure and explicit inheritance. Exercise the launcher with the existing job-control/behavior suites. Real account authentication remains an opt-in manual integration check.

Later increments may add LastPass, encrypted-file adapters, SSH agent selection and OTP with their own trust-boundary reviews. Do not implement generic command-string credential providers or automatic OTP prompt scraping.

Source: [1Password op run reference](https://www.1password.dev/cli/reference/commands/run).
