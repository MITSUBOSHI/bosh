# bosh

A secure, simple shell by design, written in Rust. bosh minimizes implicit execution, makes trust explicit, and keeps daily interaction understandable. Security is an engineering goal, not a sandbox guarantee. POSIX.1-2024 compatibility is a mandatory goal; `[[ ... ]]` and arrays follow zsh's default behavior. bosh also explains where environment variables came from and which configuration files direnv loaded.

**This is an experimental release.** Basic operations work, but full POSIX conformance and the required zsh extensions are incomplete. Read the [implementation status](docs/implementation-status.md) before considering a switch to your default shell.

## Build and run

Linux packages target Ubuntu 24.04 and Arch Linux on x86_64. macOS support for Apple Silicon and Intel is experimental, with native CI awaiting owner approval. Input and environment variables are UTF-8. `rust-toolchain.toml` pins Rust 1.101.0, the [latest stable release](https://blog.rust-lang.org/2026/12/24/Rust-1.101.0/) verified on 2026-12-30.

```sh
cargo build --release --locked
./target/release/bosh
./target/release/bosh -c 'files=(one "two three"); printf "%s\n" "${files[2]}"'
./target/release/bosh -c '[[ "notes.txt" == *.txt ]] && echo matched'
```

bosh evaluates commands itself and starts external programs directly. It does not delegate entire scripts to another shell. Input can also come from `-c`, a script file, or standard input.

## Install

Version 0.2.1 installs `bosh` and a `bosh-shell` compatibility link; the package name remains `bosh-shell`. It cannot coexist with an unrelated package that owns the `bosh` executable. Published downloads are listed on [GitHub Releases](https://github.com/MITSUBOSHI/bosh/releases); build this version from source until its release assets are published.

```sh
# Ubuntu 24.04, x86_64: after v0.2.1 assets are published, download the .deb and SHA256SUMS
sha256sum --ignore-missing --check SHA256SUMS
sudo apt install ./bosh-shell_0.2.1-1_amd64.deb

# Arch Linux, x86_64: after v0.2.1 assets are published, download the .pkg.tar.zst and SHA256SUMS
sha256sum --ignore-missing --check SHA256SUMS
sudo pacman -U ./bosh-shell-0.2.1-1-x86_64.pkg.tar.zst

# macOS: experimental source build, native runtime validation pending
brew install MITSUBOSHI/tap/bosh-shell  # installs the version currently published in the tap

# Run as a child shell
bosh
```

Homebrew downloads the checksummed source and pinned Rust toolchain; a prebuilt macOS bottle is not provided yet. No package changes your login shell or `/etc/shells`. There is no APT repository or AUR listing yet, so plain `apt install bosh-shell` and `yay -S bosh-shell` are not supported install routes.

See [distribution and verification](docs/distribution.md). The current [LICENSE](LICENSE) is MIT-derived with additional use restrictions, not standard MIT. Packages retain the full license and dependency notices.

## Inspect the environment

```sh
export EDITOR=vim
bosh-env explain EDITOR
bosh-env history EDITOR
bosh-env list
```

The explanation interface redacts values and shows their source and export state. Change history records names and sources, not previous values. Standard commands such as `set` and `export -p` still display values; they are not redacted interfaces.

## Integrate with direnv

Synchronization is currently explicit. bosh uses direnv's existing authorization state and never grants permission automatically.

```sh
cd ~/projects/myapp
bosh-env sync-direnv
bosh-env files
bosh-env explain DATABASE_URL
bosh-env show-file 2
bosh-env edit-file 2
```

Use the IDs printed by `files`. `show-file` explicitly displays file contents, including any secrets they contain. `edit-file` selects `VISUAL`, then `EDITOR`, then `vi`. Each variable currently names a single executable; arguments and shell syntax are not interpreted. After editing, use the usual direnv authorization and synchronization workflow.

To record nested files such as `.env`, explicitly load the helper from your authorized `.envrc`. Adjust the absolute path for your checkout:

```bash
source /absolute/path/to/bosh/integration/direnv.bash
bosh_dotenv .env
# Use bosh_source_env ./other.envrc for additional configuration files.
```

The helper does not automatically replace existing `dotenv` calls. Without it, environment differences and the main `.envrc` can be inspected, but nested load paths cannot be traced. A file-load record does not establish the assignment line for an individual variable.

## Plugins

Load trusted local bosh plugins explicitly:

```sh
bosh-plugin load /absolute/path/to/bosh/examples/plugins/project.plugin.bosh
bosh-plugin list
project_info
bosh-hook list
bosh-hook remove precmd project_prompt
```

Plugins define functions, change the environment, and register `precmd` or `preexec` hooks. Files start with `# bosh-plugin v1`. Repeated successful loads are ignored, and hooks run only during interactive input. There is no automatic download; [login mode](docs/login.md) loads fixed bosh-specific startup paths. Plugins execute with your shell's permissions; initialization side effects are not rolled back on failure.

See the [plugin contract](docs/plugins.md) for authoring and lifecycle rules. Existing zsh plugins may need porting: this interface does not provide ZLE, compdef, autoload, or general zsh compatibility.

## Validate

Comparison tests require zsh, direnv, Python 3, and standard Unix utilities. Tests use temporary directories and controlled environments rather than personal configuration.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python3 scripts/test_pty.py
python3 scripts/test_plugins_pty.py
```

Line editing, completion, and in-memory history use rustyline. Command history is not automatically written to disk. Input beginning with a space is also excluded from in-memory history.

See [the threat model](docs/decisions/0008-secure-simple-shell.md) for implemented defenses and remaining work.

See [the documentation](docs/README.md) for the design and implementation plan, and [the security policy](docs/security.md) for protections and limitations. Project documentation is maintained in English.

Interactive dotfiles can explicitly load a native startup plugin with `bosh --init-plugin PATH -i`. See [plugin startup](docs/plugins.md#explicit-interactive-startup). Interactive sessions automatically load `${XDG_CONFIG_HOME:-$HOME/.config}/bosh/init.bosh`, then `$HOME/.boshrc`, when present. Both require a `# bosh-plugin v1` header and the plugin loader's file checks. Non-login scripts and `-c` do not load them. Use `--noprofile -i` for recovery; [login mode](docs/login.md) adds `-l`, `--login`, login invocation names and `--noprofile` recovery.

## Interactive customization

Native widgets/key bindings, private shared history, and prompt themes are available through an explicit startup plugin. Use `bosh-bind`, `bosh-widget`, `bosh-history`, and `bosh-prompt`; see the [interactive guide and example](docs/interactive.md). Persistence is off by default. Leading-space commands are excluded, but secrets are not detected automatically. This is a bosh API, not compatibility with zsh's ZLE plugins or themes.

Run `python3 scripts/test_interactive_pty.py` after `cargo test --locked` to verify the interactive features, including two-session history sharing and Unicode editing.

## Command-scoped API keys (development)

Use `bosh-credential` profiles to reference private files or 1Password items and supply values only when a fixed command starts. Wrap Codex or another CLI in a function without exporting keys into the parent shell. See [credential profiles](docs/credentials.md) for setup, formats, and trust boundaries. Available since v0.2.0.
