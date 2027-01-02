# Login-shell support (development)

Available in v0.2.0 and later; `~/.boshrc` loading is available in v0.2.1 and later.

```sh
bosh -l                 # login shell; interactive if stdin is a terminal
bosh -li                # explicitly interactive login
bosh -lc 'printf hello' # login configuration, then one command
bosh --login --noprofile -i  # rescue session without automatic configuration
```

An invocation name beginning with `-`, such as `-bosh`, also enables login mode. This is how login programs and SSH typically invoke the configured account shell. `-l` and `--login` are equivalent. Supported short options `l`, `i`, `c` and `s` can be combined. `-c` takes its command from the next argument; the following argument becomes `$0` and remaining arguments become positional parameters. `-s` preserves following option-like arguments as positional parameters; an immediately following `--` is consumed. Put login/interactive flags before `-s` or in the same cluster (for example `-ls`). `--` before a script allows a filename beginning with `-`.

## Startup order

Login mode loads these optional files in order:

1. `/etc/bosh/login.bosh`
2. `${XDG_CONFIG_HOME}/bosh/login.bosh`, falling back to `${HOME}/.config/bosh/login.bosh`
3. For interactive sessions, `init.bosh` in the same user directory
4. For interactive sessions, `$HOME/.boshrc`

Non-login interactive sessions (plain `bosh` in a terminal or `bosh -i`) load `init.bosh`, then `$HOME/.boshrc`.

All files use the existing plugin format, starting with `# bosh-plugin v1`. The existing dotfiles `init.bosh` can be used unchanged. A login-only file is optional, for example:

```sh
# bosh-plugin v1
export EDITOR=vi
```

The user configuration root and HOME are taken from the inherited environment before startup and must be absolute when used. Missing automatic files are ignored. Missing HOME and XDG_CONFIG_HOME skip user files. There is no search in the current directory. Plugins must satisfy the existing loader's ownership, permission, size and parsing checks; group/world-writable files are refused. Symlink aliases are canonicalized by that loader. Startup files execute as trusted user code and their side effects are not rolled back.

`--init-plugin PATH` selects an explicit interactive initializer instead of the automatic user init.bosh and .boshrc; login profiles still run first. `--noprofile` suppresses all automatic files, including init.bosh and .boshrc, but not an explicitly selected initializer. Nonzero initialization, parse/trust failures and explicit `exit` stop startup before reading command input. Successful `return` returns from the startup plugin. Plain interactive startup uses the same validated initializer as interactive login.

Non-login `-c`, scripts and piped input do not load these files. Login noninteractive execution loads login.bosh but not init.bosh or .boshrc. History remains off unless trusted startup code enables it.

## Compatibility and deployment

bosh does **not** automatically source `/etc/profile`, `~/.profile`, `.zprofile`, `.zshrc`, or ENV/BASH_ENV. Arbitrary host startup files may depend on syntax not yet implemented. Review required environment settings and port them to login.bosh; explicitly sourcing reviewed compatible files is possible. This is not full POSIX startup conformance, and no logout script is implemented.

CLI login support does not change the account shell or register an executable in `/etc/shells`. Before a separate account migration, verify the installed absolute executable, both login and noninteractive terminal behavior, host-required environment setup and a recovery route. Keep a working administrative/session connection. The current bataille deployment can keep its existing zsh entry hook while the new binary is tried with `bosh -l`; no chsh is performed by this feature.

See [the design decision](decisions/0010-login-shell.md). Automated tests use synthetic user profiles, real PTYs and argv[0] substitution. They do not modify /etc/bosh or claim an end-to-end sshd/PAM deployment test.
