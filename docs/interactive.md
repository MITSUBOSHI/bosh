# Interactive editor, shared history, and prompts

Date: 2026-12-31. Status: implemented and tested on Linux x86_64.

## Design

Extend rustyline's native editing rather than emulate zsh's ZLE internals. An explicit startup plugin or the fixed [interactive login initializer](login.md) is the configuration entry point. Defaults remain the existing fixed prompt and memory-only history. The dotfiles plugin explicitly enables the new features. Ordinary non-login scripts and `-c` invocations do not automatically read or write history.

### Editor contract

- `bosh-bind KEY ACTION`: bind a key to an editor action. Keys: `^A` through `^Z`, `^]`, `Enter`, `Tab`, and `Alt-CHAR`. Control-letter case is normalized; `^M`/`^J` are aliases for Enter (both CR and LF), and `^I` is Tab. Actions: `complete`, `accept-line`, `reverse-search-history`, `history-search-backward`, `history-search-forward`, `clear-screen`, `beginning-of-line`, `end-of-line`, `backward-char`, `forward-char`, or `widget:NAME` / `empty:NAME`.
- `bosh-bind --remove KEY`: restore the line editor's default binding. `bosh-bind` lists custom bindings.
- `bosh-widget NAME FUNCTION`: register an existing shell function as a widget. `bosh-widget` lists registrations.
- A widget receives the current input as `$1` and its UTF-8 byte cursor offset as `$2`. It can assign `BOSH_BUFFER` and `BOSH_CURSOR` to replace the input/cursor. These variables start with the original buffer/cursor. A missing cursor update is clamped to the new buffer; a non-boundary/invalid offset fails safely.
- Widget callbacks run after rustyline releases raw terminal mode, so interactive tools such as peco can use the terminal. Invocation does not execute or add the input to history. The edited text requires Enter to execute. `empty:NAME` runs only on an empty primary input; otherwise the key retains its normal behavior.
- Callback failure restores the original editing buffer. Caller status, positional arguments, control flow, errexit, and prior editor variables are restored. Other effects, including cd and arbitrary trusted code execution, persist. Explicit exec is not contained. Callbacks are not a sandbox or a port of zsh ZLE APIs.

### History contract

- `bosh-history enable ABSOLUTE_FILE [LIMIT]`: explicitly enable shared persistence; default limit 1000, maximum 10000. Parent directory must be private and owned by the user (created if absent).
- `bosh-history off`: stop disk access and retain memory history. `bosh-history list`: print escaped entries with indices. `bosh-history clear`: clear the active store and memory.
- Store complete accepted commands, including multiline commands, before evaluation. Do not store blank input, commands whose first character is a space, interrupted/incomplete input, widget invocations, or consecutive duplicates. Leading space is a deliberate exclusion mechanism, not automatic secret detection.
- Refresh from disk before each new primary prompt. An already displayed prompt refreshes after its current input is submitted/cancelled; there is no background mutation of active input. Concurrent sessions merge under a bounded advisory lock, then atomically replace the bounded JSON-lines file. Limit both records and total size (4 MiB); cap individual records at 64 KiB. UTF-8 JSON preserves multiline commands as single records.
- Use mode 0700 for the final directory and 0600 for new files. Reject symlink final directories/files, non-regular files, wrong ownership, shared permissions, and multiply linked history/lock files. Hold a separate stable lock during read/merge/write. No history content is included in diagnostics. Local filesystems with advisory locking/atomic rename are required; NFS and hostile same-user processes are outside the guarantee. Ancestor directories remain trusted filesystem configuration.
- On persistence errors, report the failure and continue editing with memory history. Never silently overwrite malformed or unsafe history. Disabling history is explicit and inherited environment variables cannot enable it.

### Prompt contract

- `bosh-prompt theme plain|context|git`: choose a built-in template. Plain remains `bosh$ `. Context adds user, host, and cwd; git also adds the branch and previous exit status.
- `bosh-prompt format TEMPLATE`, `bosh-prompt continuation TEMPLATE`, `bosh-prompt color auto|never` configure presentation. `bosh-prompt` displays settings.
- Supported tokens: `{user}`, `{host}`, `{cwd}`, `{git}`, `{status}`, `{error}`. `{status}` always shows the numeric exit status; `{error}` is empty for success and shows ` [exit: N]` for failure. Templates and substituted values are data, never eval or shell expansion. Unknown tokens are rejected. Terminal control and bidi formatting characters are escaped. Each substituted label is limited to 1024 characters and expanded token output to approximately 8 KiB. Color is generated internally, honors NO_COLOR/TERM, and does not contribute to display width.
- Git information reads bounded regular HEAD/gitdir metadata only when `{git}` occurs; it never runs git, PATH helpers, configuration or hooks. It inspects at most 64 ancestors and 4096 bytes per metadata file. Bare repositories and Git environment overrides are not interpreted. Final .git/HEAD file symlinks are rejected; directory components, including a gitdir target, may resolve through symlinks and are not an isolation boundary. Slow network/FUSE filesystem operations are outside the deadline guarantee. Detached HEAD is displayed as `HEAD`. Use `bosh-prompt right TEMPLATE` for a right-aligned prompt, or an empty template to disable it. It is hidden during continuation/search, acceptance, multiline/control input, or when it would overlap the input. Terminal resize and Unicode display widths are handled on redraw.

## Threat boundaries and validation

History contains potentially sensitive command text. Persistence is owner-requested and opt-in; permissions, locking, size limits, corruption handling, and error redaction protect storage. Widgets are explicitly trusted functions, while editing buffers and selection results are data until Enter. Prompt labels from the filesystem, Git, or environment must not execute code or terminal escape sequences.

Use unit tests for prompt rendering, malformed templates, unsafe paths, history round trips, limits, concurrent writers, and widget state preservation. PTY tests must demonstrate key bindings, buffer replacement without execution, blank-Enter behavior, Unicode cursor handling, real cross-session history refresh, history exclusion/multiline handling, prompt/status display, and terminal recovery. Re-run existing shell/plugin/PTY/packaging checks. Adapt dotfiles and its isolated tmux/direnv tests to the new contract.

## Remaining scope

This is a bosh-native equivalent of the requested daily-use capabilities, not complete ZLE compatibility. Zsh plugins, RPROMPT, arbitrary escape-based themes, persistent editing undo state, and live history updates during active input remain separate work.

## Example startup plugin

```sh
# bosh-plugin v1
bosh-history enable "${XDG_STATE_HOME:-$HOME/.local/state}/bosh/history.jsonl" 10000
bosh-prompt theme git
bosh-prompt color auto
bosh-bind '^P' history-search-backward
bosh-bind '^N' history-search-forward
bosh-bind '^R' reverse-search-history
show_files() { ls -aCF; }
bosh-widget files show_files
bosh-bind Enter empty:files
insert_pwd() { BOSH_BUFFER='pwd'; BOSH_CURSOR=3; }
bosh-widget pwd insert_pwd
bosh-bind '^]' widget:pwd
```

Run with `bosh --init-plugin /absolute/path/to/init.bosh -i`. Enter on an empty primary input lists files. Ctrl-] inserts `pwd`; it does not execute it. A widget may perform its own explicitly programmed side effects, such as changing directory. The prompt/direnv hooks refresh after a widget redraw, while preexec hooks run only when a submitted command is evaluated.

`bosh-history off` stops persistence for subsequent commands. `bosh-history clear` clears the valid active store and memory; other sessions pick up the empty store at their next fresh prompt. A command enabling history is not retroactively copied from memory to disk; commands disabling/clearing it are processed under the previous setting before the built-in takes effect. After a disk error, memory retains the current input; the next successful refresh replaces it with the persisted store. Unsupported/oversized entries are not recorded.

The JSONL format is private to bosh, not the zsh history-file format. This increment does not import existing zsh history. Lock timeouts, malformed data, and unsafe permissions produce diagnostics and never silently overwrite existing data. Clear also refuses malformed files; repair or remove those deliberately outside the shell.

Validation: Rust unit/integration tests plus `scripts/test_interactive_pty.py`, the existing terminal/plugin PTY suites, and the dotfiles integration suite. Coverage includes two live sessions, restart and Ctrl-R, shared prefix search, exclusion, multiline records, disable/clear, concurrent writers, bad permissions/symlinks/hard links, callback failure, Unicode byte cursor placement, an interactive selector, removed bindings, prompt status/Git, NO_COLOR, escape injection, and PATH helper non-execution. Full ZLE compatibility, network filesystems, and prolonged daily-use evaluation are not claimed.

Tab completion includes PATH commands, shell functions and filenames. `~/` uses the current shell HOME, and `cd` candidates are limited to directories. Tab completes a common prefix; another Tab lists ambiguous matches. `bosh-bind Tab complete` restores completion explicitly. Completion never executes external tools; programmable subcommand/option completion remains unimplemented.
