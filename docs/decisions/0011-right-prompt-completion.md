# Right prompt and interactive completion

Restore the migrated dotfiles layout: user/host on the left, current directory on the right. Keep {status} as an explicit numeric token and add {error}, empty on success and a labelled `[exit: N]` status on failure. Add `bosh-prompt right TEMPLATE`, disabled by default. Render right text through the existing safe token renderer; no evaluation or external helpers.

A display-only rustyline hint renders padding and right text, with no completion insertion. Rustyline tracks its width for cursor movement and screen clearing. Determine columns with TIOCGWINSZ and display widths with the already locked unicode-width dependency. Force redraw while right text is configured so typing and deletion cannot leave overlapping text. Resize positioning updates on redraw (including the next keypress). Hide on insufficient space, multiline/control input, continuation/search prompts, final acceptance and terminals with no usable dimensions. Right text never enters the editable buffer or completion/history.

Fix ~/ path completion without enabling account lookup or mutating process HOME: use the shell's current HOME, literal directory reads and escaped candidates. Preserve quoted tilde literal semantics. Include shell functions in command candidates, deduplicate results, filter cd candidates to directories, use list-style completion and expose `bosh-bind Tab complete`. Do not execute a tool to obtain candidates; programmable git/npm/etc completion remains out of scope.

Verify actual PTY input/Tab and screen positions, overlap/resize/wide-character behavior, literal escaped filenames and current HOME updates. Deploy only the reviewed prompt/binding changes to bataille; preserve existing sessions and rollback files.
