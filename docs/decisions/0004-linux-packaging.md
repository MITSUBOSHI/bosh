# ADR-0004: Separate distribution packaging from shell naming and publication

Date: 2026-12-31. Status: packaging approach implemented; custom license adopted; public package repositories pending.

## Context and decision

Users want Debian/Ubuntu installation through APT and Arch Linux support. Debian's existing unrelated bosh package owns the expected command name, so distribution packages install `bosh-shell` without replacing bosh or sh. The source project and Cargo binary retain the bosh name.

Use a shared staged payload, a Debian binary-package builder with computed library dependencies, and a generated Arch PKGBUILD with a checksummed source archive. Test each distribution in containers and keep host login configuration unchanged. Target x86_64 first; add architectures only after native validation.

## Consequences

Users initially install local `.deb` or `.pkg.tar.zst` artifacts. APT repository hosting/signing, AUR enrollment, and official archive acceptance are separate release operations. The owner subsequently selected an MIT-derived license with restrictions on cyberattack and violent uses. Packages include the full custom text and CI can upload tested artifacts. This is not standard MIT; see the [licensing policy](../licensing-policy.md). See the [distribution design](../distribution.md).
