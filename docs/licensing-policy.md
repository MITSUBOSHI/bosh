# Licensing policy requirements

Date: 2026-12-31. Status: owner intent recorded; no license adopted.

This document is a design requirement, not a license or grant of rights. MIT adoption is on hold. No LICENSE file or Cargo license declaration has been added, and public binary artifact upload remains disabled by the existing license gate.

## Confirmed owner intent

- Permit personal use and ordinary workplace use of bosh as a shell, including work for commercial businesses.
- Restrict selling derivative products based on bosh.
- Restrict incorporating or bundling bosh into commercial products.
- Continue pursuing Debian/Ubuntu and Arch installation support.

Business use is distinct from commercializing bosh itself. A company employee using bosh to develop an unrelated product should not become a prohibited use merely because that work earns revenue.

## License selection implications

MIT and GPL do not implement a prohibition on commercial derivative products. A generic noncommercial restriction also fails to capture the requested permission for ordinary workplace use. PolyForm's published options distinguish noncommercial use, internal use, and restrictions on competition; none should be adopted merely because its title sounds close to these requirements.

Evaluate a source-available license with carefully defined permitted uses, restricted productization, and distribution permissions. Do not append restrictions while continuing to label the result as MIT or an OSI-approved open-source license. Review the final text with qualified licensing counsel before adoption, including compatibility with third-party code.

## Unresolved boundaries

The following are proposals or questions for drafting, not additional owner-approved restrictions or permissions:

- Permit packaging, mirrors, and ordinary redistribution for installation without treating those activities as selling a derived product. Define treatment of commercial Linux distributions and installation media explicitly.
- Define whether internal modifications, redistribution of free forks, and embedding in internally used tools are permitted.
- Define whether paid support, consulting, hosted terminals, and managed services are restricted.
- Distinguish independent plugins and programs run from bosh from copies or derivatives of bosh itself. Do not automatically impose the core license on all plugin authors.
- Define what constitutes a commercial product, incorporation, sale, and a derivative product, rather than relying on an ambiguous ban on commercialization.
- Decide whether exceptional permission is ever available; no commercial licensing program is assumed.

## Distribution consequences

The intended restrictions would not meet the OSI Open Source Definition and should not be planned for Debian main, whose DFSG requirements include free redistribution and non-discrimination by field of use. Other archive sections require their own eligibility review; they are not guaranteed alternatives.

A privately operated APT repository remains technically possible once the license permits the necessary distribution. AUR supports recipes for non-free software, but source retrieval, building, and any redistribution must comply with the final license and AUR rules. Neither packaging support nor a public GitHub repository substitutes for those permissions.

## Next step

A proposed [license draft](licensing/license-draft.md) and [use-case matrix and review notes](licensing/review.md) are available for owner review. Draft 0.1 proposes explicit exceptions for package redistribution, paid general-purpose Linux distributions, and support services. These details require approval; they are not an adopted grant. Until the owner approves the text, preserve the existing no-license state and do not publish binary artifacts or submit an AUR package.

## Sources

- [OSI Open Source Definition](https://opensource.org/osd)
- [Debian Free Software Guidelines](https://www.debian.org/social_contract#guidelines)
- [PolyForm license comparison](https://polyformproject.org/licenses)
- [AUR submission guidelines](https://wiki.archlinux.org/index.php/AUR_submission_guidelines)
