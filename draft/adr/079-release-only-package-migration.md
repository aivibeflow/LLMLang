# ADR-079 — Support package migration only between releases

- **Status** — Accepted
- **Accepted** — 2026-12-15
- **Date** — 2026-12-15
- **Decision owners** — LLMLang project
- **Scope** — Package format changes, historical builds and agent responsibility
- **Related** — [Language versions](038-composite-language-version.md), [exact dependency pins](061-exact-package-dependency-versions.md), [unified imports](061-exact-package-dependency-versions.md#unified-imports-and-foreign-declarations), [publication identity](061-exact-package-dependency-versions.md#content-addressed-versions-and-replay)

## Context

A package may change format several times while a feature is under
development. Keeping every intermediate reader, builder and conversion
path working would turn each experiment into a permanent compatibility
obligation. Agents can update active packages when the change is mechanical.

## Decision

LLMLang supports package migration **only between released versions**.
Both the source and destination must be explicitly released. The current
development revision builds and verifies packages in its own format.
The project does not support building packages on older unreleased
revisions or migrating to or from those revisions.

The project explicitly designates a version as a release.
Use the release record to identify the package revision and applicable
format. A commit on `main`, an entry in the server catalog, a version
label, a language edition, a wire profile or a `VersionHash` alone
does not establish release status. If either endpoint lacks release
evidence, do not claim a supported migration. Release status is external
to semantic identity and dependency resolution.

| Situation | Required work |
| --- | --- |
| Released source and released destination | Use the release migration procedure. Verify the source, convert dependencies before consumers, record identity mappings and verify the destination before publication. |
| Current development revision | Build and verify the active packages, fixtures and examples using the current toolchain. |
| Either endpoint is unreleased, including a release being prepared | Update active inputs for the current format. A rehearsal on candidate artifacts is development evidence only. |
| Older unreleased revision | No obligation to rebuild it, maintain its reader or supply a migration path. |

This rule limits support for changes **across versions**. It does not
change normal dependency replacement, single-version resolution, or
replay with exact inputs within a supported format. The choice of direct or staged release paths, downgrade support
and cross-version ABI compatibility are separate decisions. Server state recovery remains separate.

## Pre-release function replacement

Before the first language release, maintain the current functions in
each development catalog. Replace obsolete implementations with reviewed
current bodies. Recompute body and implementation identities, repin callers
and providers, regenerate bindings, manifests and indexes, and verify the
new graph and proof inputs before removing superseded records. Check for
remaining references across the supported selections. Keep live alternative
profiles and required private helpers. A missing public binding alone is
insufficient evidence of obsolescence.

Preserve provenance in Git. Retain a separate test fixture only when
needed for comparison, rejection or replay. Never count a correction as
proof of equivalence with a rejected body. Compare supported unchanged
programs under their exact inputs and test corrected functions against
their current contracts. Record the disposition of every affected row.
No release pair exists before the first release. Once releases exist,
the release rules above apply to their immutable artifacts.

## Agent procedure

For small, unambiguous format changes the agent making the change also
updates affected packages and dependents in the same change set. For
example, regenerate a renamed field with unchanged meaning from its
authoritative input. Use the current authoring or generation tools.
Do not add a compatibility branch, persistent converter or CI job solely
for a previous development revision.

Recompute affected identities, pins and indexes. Recheck contracts and
proof applicability, build and run the affected tests with the current
toolchain. Preserve immutable originals and publish only validated
outputs. Report the affected packages, commands and results.

A minor difference is a semantics-preserving edit, independent of version
numbering. If a change requires guessing a provider, type, ABI, default
value or contract, stop that conversion and report the unresolved choice.
Never reinterpret old bytes under a new profile or weaken validation.

## Acceptance

- Exercise release migration on identified release inputs, including
  exact dependency mappings, verification and rollback after failure.
- Exercise a mechanical development change on current inputs. The result
  must build without invoking an earlier development toolchain.
- Check both mixed directions and two development revisions. None qualify
  as supported migrations, even if a retained converter can read them.
- Use archived packages as immutable evidence or focused codec vectors.
  Retaining them creates no blanket historical build or replay requirement.
