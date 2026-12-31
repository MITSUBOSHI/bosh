# Login-shell invocation

Status: implemented on development main after v0.1.1.

Recognize -l/--login and an argv[0] beginning with '-' as login mode. Support combined -li/-il/-lc/-lic flags, explicit -- argument separation and positional arguments. Preserve non-login -c/script startup behavior. Login mode and interactive mode are independent; -lc executes its command and never enters a prompt.

Login startup order is /etc/bosh/login.bosh, then $XDG_CONFIG_HOME/bosh/login.bosh (or $HOME/.config/bosh/login.bosh). Interactive startup (login or non-login) loads the corresponding init.bosh unless --init-plugin explicitly selects another init file. Missing automatic files are ignored; unsafe, invalid, failing or explicitly exiting files stop startup. Files use the existing bosh-plugin v1 header and loader trust/size/parse checks. They are trusted code, not a sandbox. The inherited config root is fixed before startup and must be absolute; no current-directory search. A missing HOME/XDG root skips user files. --noprofile skips all automatic startup, but still permits an explicitly requested --init-plugin.

Do not automatically source /etc/profile, ~/.profile or zsh startup files: current POSIX coverage cannot reliably execute arbitrary host startup scripts. A login plugin may explicitly load a reviewed compatible script. This is a bosh-specific startup contract, not full POSIX shell conformance. ENV/BASH_ENV remain uninterpreted in this increment. No automatic logout script.

The startup path runs before reading stdin or the command/script, so startup exit and failures do not consume command input. Arguments and the login invocation name are available to startup. Interactive signal handling is enabled before interactive startup. Amendment: plain interactive startup also loads init.bosh so direct bosh invocation retains personal prompt and editor settings. Explicit --init-plugin overrides that automatic initializer; --noprofile remains the recovery path.

Test synthetic HOME/XDG profiles, argv[0], flags/order, noninteractive isolation, argument preservation, startup exit/failure, unsafe file permissions and rescue mode. Validate actual terminal startup independently. Installing a login-capable binary does not change /etc/shells or the account shell; host adoption remains a separate operational decision.
