# Command-scoped credentials

Available on development main after v0.1.1. This feature is not included in the v0.1.1 release downloads.

bosh can remember where a key lives and supply it when a command starts. Store references in a private JSON profile, then explicitly invoke that profile. Nothing is discovered or unlocked when changing directories. No values are exported into the parent shell, cached, or copied into bosh's environment history.

## Wrap a command

For example, save this as `/home/you/.config/bosh/credentials/codex.json`, replacing every example path with the real absolute path. The executable path is fixed so a project-local PATH entry cannot replace the recipient.

```json
{
  "version": 1,
  "command": "/home/you/.local/bin/codex",
  "inherit": ["HOME", "PATH", "TERM", "LANG"],
  "env": {
    "OPENAI_API_KEY": {
      "file": "/home/you/.config/secrets/openai.key",
      "format": "text"
    }
  }
}
```

Create the key file using a trusted editor or password-manager workflow, not a command containing the literal key. Set the profile and key file permissions to 0600 and keep their parent directories private (0700). bosh refuses unsafe files and does not change permissions automatically. File paths inside JSON do not expand `~`, `$HOME`, glob patterns or command substitutions. `text` preserves the contents except for one trailing LF/CRLF.

Define this function in an explicitly loaded bosh plugin or in the current session:

```sh
codex() {
    bosh-credential run /home/you/.config/bosh/credentials/codex.json -- "$@"
}
```

Now `codex`, `codex --help`, and `codex exec 'your task'` use the profile. Arguments, including spaces and empty strings, are forwarded unchanged. The configured absolute executable is launched directly; it does not call the function again. This is a function wrapper, not a new alias implementation. Remove the wrapper from the plugin and start a fresh session to return to normal command lookup.

Inspect the mapping without loading the key:

```sh
bosh-credential inspect /home/you/.config/bosh/credentials/codex.json
```

Inspection displays the executable, inherited variable names and source references, never the resolved values. A missing credential file does not prevent inspection. Changing a key file takes effect on the next invocation, without restarting bosh. A profile is read afresh each time, so its contents and parent directories must be trusted.

bosh supplies an environment; the target CLI determines how it authenticates. For Codex, configure the desired provider's `env_key` and authentication method in Codex's own trusted configuration; setting OPENAI_API_KEY alone is not a guarantee that an existing ChatGPT login is replaced. bosh never invokes `codex login --with-api-key` automatically because that may persist credentials. For Claude Code, select its API-key authentication intentionally and use the corresponding variable. Existing CLI login flows can be used directly without this feature. Neither CLI's approval or sandbox settings are disabled by the wrapper.

## Existing JSON and dotenv files

Select a top-level JSON string without importing other fields:

```json
{"file": "/home/you/.config/secrets/keys.json", "format": "json", "key": "openai"}
```

Or select a variable from a literal dotenv file:

```json
{"file": "/home/you/.config/secrets/api.env", "format": "dotenv", "key": "OPENAI_API_KEY"}
```

Replace the mapping value in the first example with one of these objects. Only the selected value is passed to the target. dotenv supports blank lines, full-line `#` comments and `NAME=VALUE`, with optional matching outer quotes. It does not execute shell syntax, expand variables, decode backslash escapes or interpret inline comments. It rejects `export`, malformed entries, duplicate names and multiline quoted values. JSON selects a top-level string only; it does not interpret JSON paths. Empty selected values and NUL are rejected.

Every source must be a private regular UTF-8 file owned by the current user or root. Final symlinks, FIFOs, shared permissions and files larger than 64 KiB are rejected. Total mapped values are capped at 64 KiB; at most 32 mappings and 64 inherited names are supported. Ancestor directories are trusted, and network/FUSE filesystem calls have no guaranteed deadline.

## 1Password

Use a separate profile for 1Password references:

```json
{
  "version": 1,
  "provider": "onepassword",
  "op": "/usr/local/bin/op",
  "command": "/home/you/.local/bin/codex",
  "inherit": ["HOME", "PATH", "TERM", "LANG"],
  "env": {
    "OPENAI_API_KEY": {"op": "op://Development/OpenAI/credential"}
  }
}
```

Choose the actual absolute paths for your installation (including Homebrew's prefix on macOS). bosh delegates to `op run -- COMMAND ARG...` with default output masking. Authentication, unlocking, session storage and Vault access remain with the installed 1Password CLI. File sources and 1Password sources cannot be mixed in one profile. Inherited values containing op:// are rejected to prevent unlisted reference resolution; references must be literal, without `$` expansion.

Only synthetic provider integration tests are automated. Real account authentication, desktop integration, provider output masking and interactive behavior depend on the installed CLI and require manual validation. No real vault or account was accessed during development.

## Boundaries

- `inherit` is explicit and required. Unlisted exported variables are excluded. Mapped names cannot overlap inherited names. No environment is automatically forwarded to SSH or another session.
- All file values are resolved in a forked child before target execution. Any read/parse failure prevents launch. Provider failure propagates; there is no fallback launch without credentials.
- File/provider contents never become shell code. Arguments are not concatenated into an evaluated command string. Redirections, pipelines, exit status and interactive job control remain available.
- Credentials are visible to the target and potentially its descendants, debuggers, dumps and privileged/same-user processes. This is not an OS isolation boundary. A trusted path is not proof that the executable or its updater is benign.
- HOME, PATH and agent sockets can expose more access than the selected key. Review the inherit list. Do not give an AI CLI broad Vault service-account tokens or arbitrary credential-provider execution rights. Providers may forward their own authentication variables to the target.
- bosh never logs resolved values itself. It cannot prevent a target or provider from printing, persisting or transmitting them. Function arguments and ordinary commands may be recorded by history: never put keys in arguments. Inspect output includes paths/item names, which can themselves be sensitive metadata.
- Profiles are not encrypted vaults. Key rotation is supported by re-reading sources, but lock/unload cannot revoke a value already received by another process. Independent memory wiping, dump hardening and token revocation are not implemented.

LastPass, encrypted vault-file adapters, SSH/OTP integration and a restricted provider-plugin protocol are planned separately; existing ordinary bosh plugins execute with the user's authority.

See [the design decision](decisions/0009-credential-profiles.md), [1Password op run](https://www.1password.dev/cli/reference/commands/run), [Codex advanced configuration](https://developers.openai.com/codex/config-advanced), and [Claude Code authentication](https://code.claude.com/docs/en/authentication).
