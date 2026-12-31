# bosh plugins and hooks

Status: initial v1 contract. This is a bosh extension, not a POSIX feature.

## Purpose and compatibility

Plugins package shell functions, environment setup, and interactive callbacks in a reusable file. They execute in the current shell using bosh's own evaluator. Existing zsh plugins are not automatically compatible: zsh modules, ZLE widgets, compdef, autoload, and unsupported language features are not provided by this interface. Port plugin code to the supported bosh language.

## Loading contract

```sh
bosh-plugin load /absolute/path/to/example.plugin.bosh
bosh-plugin list
```

A plugin is a UTF-8 regular file of at most 1 MiB. Its first line must be `# bosh-plugin v1`. Relative paths resolve against the current directory only when explicitly passed to load. Canonical paths identify plugins, so loading the same successfully loaded file twice is a no-op, including through a symlink. Recursive loading of a currently loading file fails. List output escapes control characters in paths.

The whole file is parsed before execution. Initialization executes in the current shell and can define functions, change variables, or register hooks. Environment changes record the plugin's canonical path as their source. Caller positional arguments and source metadata are restored afterward. Top-level `return` ends initialization and supplies its status. `exit` remains an explicit request to exit the shell.

Only successful initialization is registered as loaded. Failed initialization returns a nonzero status and may be explicitly retried. Runtime side effects are not rolled back: functions, variables, hooks, external files, and processes may already have changed. There is no automatic reload or unload; arbitrary shell effects cannot be reliably undone. Restart the shell to obtain a clean session.

Missing files, unsupported headers, invalid input, and recursive loads return failure without exposing file contents in diagnostics. A successful load does not imply that a plugin is safe or compatible with every future bosh version.

## Hook contract

```sh
bosh-hook add precmd my_prompt_function
bosh-hook add preexec my_command_function
bosh-hook list
bosh-hook remove precmd my_prompt_function
```

Only `precmd` and `preexec` are supported. Callbacks must name an existing shell function; arbitrary command strings are rejected. Duplicate registrations are no-ops. Registration order determines execution order. Removal of an absent registration succeeds. Lists show event and function name.

- `precmd`: runs before a fresh interactive prompt, without arguments. It does not run before continuation prompts.
- `preexec`: runs after a complete interactive command has parsed successfully and immediately before evaluation. Its first positional argument is the original input text. That text is data, not reevaluated by the hook dispatcher.

Hooks do not run automatically for scripts or `-c`. The dispatcher snapshots registrations at event start, so modifications apply to the next event. Nested dispatch is suppressed. Each callback sees the preceding command's status through `$?`; callbacks do not overwrite that status or caller positional arguments/control flow. Errexit is disabled during callbacks and restored afterward. Callback nonzero status or evaluation errors are reported, and later callbacks still run. Other shell changes intentionally persist. These rules do not contain explicit exec or external side effects.

## Trust and lifecycle

Loading is explicit execution authorization, like sourcing a script. Plugins are not sandboxed. The shell does not download code, modify startup files, search the current directory automatically, or grant direnv authorization. File inspection uses a bounded read and checks the opened descriptor is a regular file before evaluation; this is not protection against a trusted owner changing plugin code.

This initial version has no startup plugin registry, dependency resolver, completion-provider API, native dynamic libraries, or automatic plugin updates. These can be designed separately without changing standard shell behavior.

## Example

```sh
# bosh-plugin v1
project_info() { printf 'Project: %s\n' "$PWD"; }
project_prompt() { export BOSH_PLUGIN_ACTIVE=yes; }
bosh-hook add precmd project_prompt
```

Load the example explicitly and call `project_info`. Hooks activate only for subsequent interactive events. A runnable example is provided in [examples/plugins/project.plugin.bosh](../examples/plugins/project.plugin.bosh).

## Acceptance and validation

Test function availability, provenance, duplicate/cyclic loads, initialization failure and retry, source/argument restoration, malformed input, file limits, and non-regular files. Test hook ordering, duplicate/removal behavior, status and argument preservation, failure isolation, and non-evaluation of input text. Verify actual prompt and pre-execution dispatch through a PTY and ensure non-interactive commands never auto-dispatch hooks.

## Explicit interactive startup

`bosh --init-plugin /absolute/path/to/init.bosh -i` loads one v1 plugin before the first prompt. Only this exact invocation form is supported; it cannot be combined with `-c` or a script argument. The plugin uses the same validation and provenance tracking as `bosh-plugin load`. Initialization failure aborts startup rather than opening a partially configured prompt. A top-level `exit` exits with its requested status. Registered prompt hooks run after successful initialization.

In published v0.1.1, startup is explicit-only. In development builds, interactive sessions also load the fixed user init.bosh path as described below; non-login scripts and `-c` do not. An explicit initializer replaces automatic init.bosh loading. This supports the dotfiles `bosh-session` launcher without interpreting `.zshrc`, loading zsh plugins, or treating `ENV` as implemented POSIX startup behavior. The option does not sandbox configuration code or roll back its external effects.

## File trust checks (0.1.1)

Before execution, the opened plugin must be a regular file owned by the current user or root, with no group/other write bits. The final canonical path component is opened without following symlinks; initial symlink aliases are resolved as before. Insecure files are rejected without changing their permissions. These checks do not establish that the code is benign or sandbox its effects. Review plugin contents before explicitly loading them.

## Login startup

Development interactive mode loads the fixed user init.bosh unless --init-plugin overrides it or --noprofile disables automatic startup. Login mode additionally loads fixed bosh-specific login profiles. Non-login noninteractive execution does not load startup files. See [login startup](login.md) for ordering and rescue options.
