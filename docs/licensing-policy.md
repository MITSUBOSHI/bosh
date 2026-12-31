# Licensing policy

Date: 2026-12-31. Status: owner-directed license adopted for the current source tree.

The governing text is the root [LICENSE](../LICENSE): **bosh License — MIT-derived with use restrictions, version 1.0**. It uses MIT permission and disclaimer language with an additional prohibition on direct or indirect use for cyberattacks or any violent purpose. Distribution and sublicensing must preserve that restriction.

This is a custom source-available license, not standard MIT and not an OSI-approved open-source license. Cargo uses `license-file = "LICENSE"`; distribution metadata uses the project-specific identifier `LicenseRef-bosh-use-restricted`, not `MIT`. This LicenseRef is a local identifier, not a claim of SPDX license-list inclusion or external approval.

## Current scope

The new direction supersedes the earlier proposal to restrict commercial productization. Ordinary personal and workplace use, modification, redistribution, commercial use, and productization are permitted subject to the full LICENSE, including the use restriction. The old restrictions on commercial embedding, paid forks, hosted shells, and support services were never adopted and are not part of this license.

The text prohibits both cyberattacks and violent purposes, including direct and indirect use. It does not add a knowledge threshold, a special authorized-testing exception, or a precise legal definition of those terms. These broad terms can create uncertainty, including for dual-use tools and downstream distribution. No guarantee is made that the clause will be enforceable in every jurisdiction or prevent misuse. Obtain qualified legal review of scope, enforceability, contributor rights, and compatibility with dependencies before relying on it for a particular use or dispute.

Separately licensed third-party components retain their own terms. This license cannot withdraw rights granted independently by their authors. No representation is made that every third-party component may be combined with additional restrictions; dependency and provenance review remains a release responsibility.

## Distribution

Package payloads include the complete license and dependency notices. Generated Arch recipes identify the custom license. The CI metadata check validates the license-file reference and custom identifier; it is not a legal or security audit. Successful package jobs can upload test artifacts. This does not itself create a GitHub release, publish an APT repository, or submit an AUR package.

Use restrictions are incompatible with the unrestricted fields-of-use requirements of the OSI Open Source Definition and Debian Free Software Guidelines. Do not describe this project as standard MIT or plan for Debian main under these terms. Independently hosted packages and AUR recipes require compliance with the final license and applicable repository rules; acceptance is not guaranteed.

## Historical drafts

The [commercial-productization draft](licensing/license-draft.md) and its [review matrix](licensing/review.md) are retained solely as superseded, never-adopted design history. They grant no rights and impose no current restrictions. Refer to the root LICENSE for operative terms. The new license does not purport to revoke any independently granted rights for earlier material.

## References

- [MIT License text](https://opensource.org/license/mit)
- [OSI Open Source Definition](https://opensource.org/osd)
- [Debian Free Software Guidelines](https://www.debian.org/social_contract#guidelines)
- [Cargo license-file documentation](https://doc.rust-lang.org/cargo/reference/manifest.html#the-license-and-license-file-fields)
- [Arch PKGBUILD license metadata](https://man.archlinux.org/man/PKGBUILD.5.en)
