# Security reporting

bosh is experimental. It is not a sandbox, and no stable security certification or independent audit is claimed. Only the latest release is considered for fixes; older versions do not have a maintenance guarantee.

Please use [GitHub private vulnerability reporting](https://github.com/MITSUBOSHI/bosh/security/advisories/new) for suspected vulnerabilities. Include the version/commit, operating system, a minimal reproduction using synthetic data, expected versus actual behavior, and any affected trust boundary. Do not send real tokens, private history or personal configuration. Avoid publishing exploit details before a fix can be coordinated.

Reports are handled by MITSUBOSHI on a best-effort basis. Initial triage should establish impact and affected versions, develop a regression test and fix, and coordinate a new release and advisory. Do not silently replace existing release assets.

See [security design](docs/security.md) and [the threat model](docs/decisions/0008-secure-simple-shell.md) for current guarantees and exclusions.
