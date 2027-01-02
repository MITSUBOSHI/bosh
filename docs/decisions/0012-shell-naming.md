# 0012: Shell naming and distribution identity

Date: 2027-01-01
Status: Accepted (startup-file loading implemented in v0.2.1)

## Decision

| Item | Name or path |
| --- | --- |
| Project | `bosh` |
| Repository | `MITSUBOSHI/bosh` (unchanged) |
| Debian, Arch and Homebrew package/formula | `bosh-shell` |
| Primary executable and command | `bosh` |
| Linux packaged executable | `/usr/bin/bosh` |
| Target user interactive configuration | `~/.boshrc` |

`bosh` is also used by the Schily Bourne Shell and is the name of an unrelated Debian package. Distinguishing the package name does not eliminate executable-path collisions. Keep the Debian and Arch conflict declarations, never overwrite another package's executable, never claim `Provides: bosh`, and never replace `/bin/sh`. Keep the existing `bosh-shell` command compatibility symlink for upgrades from v0.1.1; `bosh` is the preferred command.

## Distribution and login

The intended package-manager commands are `apt install bosh-shell` and `pacman -S bosh-shell` once the corresponding repositories are available. Until then, use the versioned local packages as described in [distribution](../distribution.md). The Linux executable is intended to be usable as a login shell through `chsh -s /usr/bin/bosh` after explicitly verifying the installed shell, registering it with `/etc/shells` if required, and arranging a recovery route. Package installation must not change the account shell or `/etc/shells` automatically.

## Startup-file transition

The agreed target interactive configuration filename is `~/.boshrc`. Since v0.2.1, interactive sessions load `${XDG_CONFIG_HOME:-$HOME/.config}/bosh/init.bosh` first and `~/.boshrc` second when present. Both use the existing plugin ownership, permission, header, size, and syntax checks. An explicit initializer replaces both automatic files, and `--noprofile` skips them. Login-only profiles remain separate as documented in [login support](../login.md). No user files are migrated or overwritten.

This decision records naming policy; it does not publish packages, rename the repository, or change the running shell.
