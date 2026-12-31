# bosh Source-Available License — Draft 0.1

> SUPERSEDED — NEVER ADOPTED. This document records the earlier commercial-productization proposal. It is not the current license. See the [root LICENSE](../../LICENSE) and [current licensing policy](../licensing-policy.md). Statements below about no license being adopted describe the historical draft stage only.

Prepared: 2026-12-31.

**NOT ADOPTED — FOR REVIEW ONLY.** This document is a proposed license, not the license of bosh. It grants no rights to any current release, repository content, or contributor work. It must not be installed as LICENSE, represented as approved, or used to enable package publication. The proposed terms below become operative only if the necessary rights holders explicitly adopt a final version for identified material.

This is a custom drafting proposal, not MIT, GPL, Apache-2.0, PolyForm, or an OSI-approved open-source license. It has not received professional legal review. The accompanying [review notes and use cases](review.md) identify assumptions that require owner approval and questions for licensing counsel.

---

## Proposed operative terms

### 1. Parties and covered material

**Licensor** means **[LEGAL NAME OF RIGHTS HOLDER — TO BE COMPLETED BEFORE ADOPTION]**, solely to the extent that the Licensor owns or is authorized to license the relevant rights.

**You** means the individual or legal entity exercising rights under these terms. When acting for an organization, You must have authority to accept these terms for that organization.

**Software** means the bosh code, accompanying documentation, and other material explicitly designated by the Licensor as subject to the adopted version of this license. It does not include third-party material identified under separate terms.

**Modified Software** means copies or modifications of the Software, including derivative works that incorporate protected portions of the Software. Independently written implementations, compatibility alone, ordinary command output, and work products that do not incorporate protected portions are not Modified Software solely because they interact with the Software.

**Distribution** means providing copies of the Software or Modified Software to persons outside Your organization, including through downloads, packages, installation media, containers, or devices. Access to functionality without delivering copies is addressed separately in Section 4.

**Commercial Offering** means a product or service offered to others for payment or other commercial consideration, or offered without a separate charge as part of a paid product, subscription, or commercial customer offering. Revenue from unrelated business activity does not, by itself, turn ordinary workplace use into a Commercial Offering of the Software.

### 2. Copyright permission

Subject to these terms, the Licensor grants You a worldwide, non-exclusive, royalty-free copyright license to use, reproduce, execute, study, and modify the Software for the purposes permitted below, and to distribute it only as permitted by Sections 3 and 5. Section 4 limits this permission, except where an express exception applies.

#### 2.1 Personal and workplace use

You may use and modify the Software for personal activities, education, research, and ordinary internal business operations, including commercial businesses. Permitted activities include software development, administration, automation, testing, and operating Your own services with the Software as an internal tool.

You may install and integrate the Software into tools used only within Your organization. Employees and contractors may use it on Your behalf for those internal purposes. This does not authorize supplying a bosh-based product or service to customers; work for a customer is not internal merely because it is performed by a contractor.

Products, documents, services, and other work created with the Software may be commercialized when they do not incorporate the Software or Modified Software and do not provide its functionality as a service restricted by Section 4. Ordinary shell use to build or operate an unrelated product is permitted.

#### 2.2 Independent programs and plugins

You may create, use, license, and distribute independent scripts, plugins, and other programs, including commercially, if they do not include protected portions of the Software or Modified Software. Invoking the shell or using its documented interfaces does not, by itself, subject those independent works to this license.

This permission does not authorize bundling or automatically provisioning the Software as part of a Commercial Offering outside the exceptions below. It does not determine whether a particular copied or closely integrated work is legally derivative; that depends on the work and applicable law.

### 3. Permitted sharing and distribution

#### 3.1 Free sharing and forks

You may distribute the Software or Modified Software without charging for the copy, access to it, or rights to use it, provided the distribution is not part of a Commercial Offering restricted by Section 4 and complies with Section 5. Public source repositories, free community forks, and noncommercial educational distribution are permitted.

Voluntary donations are permitted when they do not condition access, features, updates, or usage rights on payment. A free download bundled with or required as part of a paid offering is not automatically permitted by this section.

#### 3.2 Package and mirror exception

You may build, sign, host, mirror, and redistribute packages of the Software through general-purpose software repositories, package managers, and installation media, including APT repositories and Arch Linux build recipes. You may make modifications needed for building, security fixes, dependency integration, packaging, and compatibility with the target operating system.

Repository operators may be commercial organizations. General repository subscriptions, operating-system support charges, and reasonable media or delivery charges are permitted, provided that:

1. The Software remains a separately identifiable component under this license, without a separate charge for the Software or a bosh-specific paid feature or access tier.
2. The distribution is a general-purpose collection of independently useful software, not a repackaged bosh product or service.
3. The exception is not used to distribute a bespoke derivative shell with new product features as a paid offering.
4. Section 5 is satisfied, and downstream recipients retain the same permitted uses and restrictions.

This exception expressly permits inclusion as a component of a paid general-purpose Linux distribution. It does not permit incorporation into a commercial application, dedicated appliance, or hardware product supplied to customers, even if that product also contains a general-purpose operating system.

#### 3.3 Support and consulting exception

You may charge for installation assistance, training, troubleshooting, or support for uses otherwise permitted by this license. Such fees must pay for the service, not for Software copies, exclusive access, usage rights, or a restricted hosted or embedded offering. Any Software distributed during the service must independently qualify under Section 3.1 or 3.2.

This exception does not permit delivering a commercial derivative product under the label of consulting, making a restricted service permissible by describing the fee as support, or selling access to bosh-specific software functionality.

### 4. Restricted productization

Unless a specific exception in Section 3 applies, the rights granted by this license do not include permission to:

1. Sell, license for a fee, rent, or provide paid access to the Software or Modified Software as a product, whether unchanged, rebranded, or extended.
2. Incorporate, embed, bundle, or distribute the Software or Modified Software as part of a Commercial Offering, including a commercial application, dedicated appliance, or hardware product. Providing it as a free component of that offering does not remove this restriction.
3. Arrange automatic installation or provisioning of the Software as an integrated component of such an offering in order to avoid delivering a copy directly.
4. Provide a paid hosted shell, managed terminal, or comparable service in which access to the Software's shell functionality is itself a supplied customer feature.

For clarity, using the Software internally to administer an unrelated paid service is permitted. A general-purpose infrastructure provider does not violate item 4 merely because a customer independently chooses to install and run the Software in the customer's own environment; the provider's own distribution or preinstallation must still qualify under Section 3.

Independent compatible products that do not copy protected portions of the Software are not prohibited merely because they compete with bosh. This license does not claim ownership of shell concepts or interfaces.

### 5. Conditions for permitted distribution

For each permitted distribution, You must:

1. Include the adopted license text and retain applicable copyright, attribution, disclaimer, and third-party notices.
2. Identify modifications and their origin sufficiently to distinguish Your changes from an official bosh release. Do not imply endorsement by the original project.
3. Provide recipients access to the corresponding source for any binary You distribute, including Your modifications and the build and packaging instructions needed for that binary, at no additional license fee, under these same terms for covered material. Separately licensed third-party components retain their own terms.
4. Apply these terms to Your contributions to the Modified Software when distributing them as part of that work, to the extent You have the necessary rights. Do not add restrictions that remove rights granted here or purport to grant rights these terms withhold.

Each recipient receives the offered permissions directly from the relevant rights holders under these terms. Redistribution does not authorize You to relicense other contributors' material more broadly.

### 6. Third-party material, trademarks, and patents

Third-party components remain governed by their applicable licenses. These terms neither remove their permissions nor override their obligations. You must have the rights necessary for any combined distribution; this license is not a declaration that all combinations are compatible.

No right to use project names, logos, or contributor identities as an endorsement is granted. Accurate identification of the Software, provenance, and compatibility is permitted to the extent the Licensor can authorize it, without implying sponsorship.

No express patent license is granted by these proposed terms. Any rights that arise independently under applicable law are unaffected. The patent position requires review before adoption and is not a claim that use is free of third-party patent rights.

### 7. Noncompliance and reinstatement

The permissions granted by this license are conditional on compliance with its terms. If You violate them, You must stop the violating activity. The Licensor may terminate the granted permissions by written notice describing the violation if You do not cure it within 30 days after receiving that notice.

Cure requires stopping the violation and taking reasonable steps to correct it, including correcting future distributions and informing affected recipients where necessary. It does not erase liability for past violations. After termination, renewed permission requires the relevant Licensor's written agreement.

Termination of Your permission does not automatically terminate permissions independently received by recipients who remain compliant. Provisions concerning restrictions, notices, disclaimers, and liability continue to apply as relevant after termination.

### 8. No warranty; limitation of liability

To the maximum extent permitted by applicable law, the Software is provided without warranties, including warranties of fitness for a particular purpose, merchantability, title, or noninfringement. No maintenance, support, security updates, or suitability as a login shell is promised.

To the maximum extent permitted by applicable law, the Licensor and contributors are not liable for losses or damages arising from use, inability to use, modification, or distribution of the Software, regardless of the legal theory. Nothing here excludes liability or rights that applicable law does not allow to be excluded.

### 9. Other rights and versions

These terms do not restrict rights available independently under applicable law. Rights not granted are reserved. Separate permission must come from a rights holder authorized to grant it; no paid licensing program, exception process, or obligation to grant exceptions is promised.

A later license version does not automatically replace the terms applicable to a copy already received. There is no automatic conversion to MIT or another open-source license. An invalid provision is severable only to the extent doing so is lawful and does not materially broaden the intended grant; unresolved effects require legal review rather than an assumption that all restrictions disappear.

---

**End of proposed terms.** Do not remove the draft status or fill the rights-holder field without the owner's adoption decision and a rights review.
