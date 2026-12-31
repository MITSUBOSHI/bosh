# License draft review and use cases

> SUPERSEDED — NEVER ADOPTED. This document records the earlier commercial-productization proposal. It is not the current license. See the [root LICENSE](../../LICENSE) and [current licensing policy](../licensing-policy.md). Statements below about no license being adopted describe the historical draft stage only.

Date: 2026-12-31. Applies to [Draft 0.1](license-draft.md).

This is an explanation of a proposed custom license, not legal advice or a current permission to use or redistribute bosh. No terms have been adopted. The draft needs owner approval and review by qualified licensing counsel before use.

## Confirmed requirements and proposed decisions

The owner confirmed that ordinary personal/workplace shell use should be permitted, while sales of bosh-based derivative products and incorporation into commercial products should be restricted. Debian/Ubuntu and Arch installation remain goals.

Draft 0.1 proposes the following additional decisions. They have not yet been approved individually:

| Decision | Proposed treatment | Reason and tradeoff |
|---|---|---|
| Internal modifications and tools | Permit within an organization | Keeps normal engineering and administration practical; does not cover supplying a product to a customer |
| Free forks | Permit under the same terms, with source for distributed binaries | Supports community work; adds a source-availability obligation beyond the confirmed requirements |
| Paid general-purpose Linux distributions | Permit normal packaging, fixes, repository subscriptions, and OS support | Makes distribution practical, but is an explicit exception to the commercial-bundling restriction |
| Hardware and appliances | Do not extend the OS exception to products delivered with bosh preinstalled | Preserves the requested productization restriction; limits OEM distribution |
| Paid support and training | Permit for otherwise allowed use | Separates professional labor from selling shell functionality; permits some businesses to earn money around bosh |
| Hosted shell functionality | Restrict when supplied to customers as a paid feature | Prevents hosted productization, while ordinary internal use and independently installed customer software remain allowed |
| Independent plugins | Permit separate licensing, including sales, if they do not copy covered code | Avoids automatically controlling the plugin ecosystem; bundling the core remains restricted |
| Patents | No express grant in this draft | Avoids assuming ownership or authority; counsel should assess whether a limited affirmative grant is preferable |
| Cure period | 30 days after written notice before termination | Provides a correction path; does not authorize violations or erase past liability |

## Use-case matrix

All outcomes below mean **under the draft if adopted**, not under the repository's current no-license state. Real facts can change a classification.

| Scenario | Draft outcome | Relevant sections |
|---|---|---|
| An employee uses bosh for daily company work | Permitted | 2.1 |
| A freelancer uses bosh to build a commercial application without shipping bosh | Permitted | 2.1 |
| A company modifies bosh for an internal engineering tool | Permitted | 2.1 |
| A contractor installs bosh on company workstations for internal staff | Permitted; may charge for installation assistance | 2.1, 3.3 |
| A company uses bosh in internal CI or server administration | Permitted | 2.1 |
| A public free fork shares modified sources under the same terms | Permitted with notices and modification identification | 3.1, 5 |
| A free fork distributes binaries without corresponding source | Not permitted | 5.3 |
| A developer sells a renamed or enhanced bosh shell | Not permitted | 4.1 |
| A commercial editor embeds bosh as its terminal engine | Not permitted | 4.2 |
| An editor automatically downloads bosh as part of its paid terminal feature | Not permitted | 4.3 |
| A user independently installs bosh and configures an editor to invoke it | Permitted; no copying or provisioning by the editor vendor assumed | 2.1, 2.2 |
| A hardware vendor ships devices with bosh preinstalled | Not permitted by the proposed distribution exception | 3.2, 4.2 |
| A public APT mirror redistributes normal bosh packages | Permitted with source and notices | 3.2, 5 |
| An AUR recipe builds and installs a normal bosh package | Permitted subject to the recipe and package distribution conditions | 3.2, 5 |
| A paid general-purpose Linux distribution includes a standard bosh package | Permitted by the explicit exception, with no separate bosh fee | 3.2 |
| A distribution sells a bespoke shell with new bosh-derived product features | Not permitted by that exception | 3.2.3, 4.1 |
| A consultant sells training or troubleshooting for a permitted installation | Permitted; cannot use support fees to sell restricted access/features | 3.3 |
| A provider charges for a managed web terminal powered by bosh | Not permitted | 4.4 |
| A VPS customer independently installs bosh inside their own instance | Permitted; unrelated infrastructure charges do not alone prohibit use | 2.1, 4 |
| An author sells an independent plugin without distributing or copying bosh | Permitted; does not automatically license the plugin under these terms | 2.2 |
| A plugin subscription also bundles the bosh executable | Not permitted unless a separate Section 3 exception actually applies | 2.2, 4.2 |
| A free project accepts optional donations without paid features or access | Permitted | 3.1 |
| A competitor independently implements a compatible shell without copying bosh | Not prohibited by this license merely because of compatibility | 1, 4 |

## Why not apply an existing license unchanged?

- MIT and GPL permit commercial redistribution, so they do not implement the requested restriction. Adding conditions and still labeling the result simply MIT would be misleading.
- [PolyForm Internal Use](https://polyformproject.org/licenses/internal-use/1.0.0) permits internal business use but does not grant distribution rights, conflicting with the package-distribution goal without additional permissions.
- [PolyForm's license comparison](https://polyformproject.org/licenses) distinguishes noncommercial use from competition restrictions. Those boundaries differ from a ban on commercial embedding generally.
- [Commons Clause](https://commonsclause.com/) focuses on selling offerings whose value derives substantially from the software. Its published explanation permits some embedding in larger commercial products, so it is not an exact match for the owner's stated policy.

The draft is not offered under any of these names and does not claim their approval. These references inform the comparison; they are not incorporated as operative terms.

## Distribution and ecosystem effects

The restrictions are outside the [OSI Open Source Definition](https://opensource.org/osd). They also do not meet the [Debian Free Software Guidelines](https://www.debian.org/social_contract#guidelines), so Debian main must not be presented as a target under these terms. The package exception does not change that classification.

An owner-operated APT repository and appropriate AUR recipes remain potential distribution routes if the final text permits their actual operation. AUR permits non-free packaging, but review the [submission rules](https://wiki.archlinux.org/index.php/AUR_submission_guidelines) and [non-free packaging guidance](https://wiki.archlinux.org/title/Nonfree_applications_package_guidelines). Acceptance is not guaranteed. Other official repository sections require independent eligibility review.

Combining restrictive terms with third-party copyleft code may be incompatible. Inventory actual dependencies, copied code, generated material, documentation, and contributor rights before adoption. Permissively licensed dependencies keep their own grants and notices; this custom license cannot take those rights away.

## Adoption checklist

1. Approve or revise the proposed decisions above, especially paid distributions, support, hosted shells, and plugin sales.
2. Identify the actual legal rights holder; a GitHub username alone is not a completed rights review. Confirm authority over contributed material and identify separately licensed files.
3. Obtain qualified review of definitions, enforceability, copyright versus contractual restrictions, patent treatment, mandatory local law, notice/cure, and contributor terms. No jurisdiction or venue has been assumed.
4. Audit the dependency and source provenance inventory against the final terms. Verify whether current dependency notices meet all obligations.
5. Decide which release first adopts the license. Preserve any rights already granted under separately licensed material; do not claim retroactive revocation.
6. Only after explicit approval, create the final root LICENSE, remove all draft markers from that final adopted text, set Cargo `license-file = "LICENSE"` for the custom license, and select an appropriate custom LicenseRef for Arch metadata. Do not invent an SPDX-listed identifier.
7. Update packaging and the artifact-publication gate deliberately. The current gate checks a standard `license =` field; custom-license support must not accidentally enable publication merely because this draft exists.
8. Verify the installed license/notices and package source availability, then explicitly authorize the intended release or repository publication.

Until those steps are completed, keep the repository's root LICENSE absent, keep Cargo license metadata unchanged, and keep binary publication disabled.
