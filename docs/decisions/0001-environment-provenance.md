# ADR-0001: Manage environment changes and provenance together

Date: 2026-12-30.

Status: requirements accepted; the proposed full provenance model is only partially implemented. See the [implementation status](../implementation-status.md).

## Context

As a personal shell, bosh must explain where environment variables were set and which files direnv used. Current values alone cannot reconstruct their origins later.

## Proposed decision

Route environment changes through a shared update boundary and record their provenance at the same time. Explicitly mark unknown origins and separate file loads from variable assignments. Leave evaluation, authorization, and unloading to direnv; bosh manages differences and observed metadata.

## Alternatives

| Approach | Benefit | Limitation |
|---|---|---|
| Store values only; search configuration on demand | Small initial implementation | Cannot reconstruct actual branches or overrides |
| Rerun configuration for inspection | Produces a fresh result | Causes side effects and does not prove past state |
| Reimplement direnv inside bosh | Unified tracing | Excessive compatibility and authorization maintenance |
| Record changes and optional integration metadata | Explains observed provenance | Requires explicit coverage limits and helper validation |

## Consequences

Introduce the shared store with the initial execution core. Current history stores names and sources without values; any future historical values must initially remain in memory. Do not promise complete direnv execution tracing. Validate common loading mechanisms first. See the [environment design](../environment.md).
