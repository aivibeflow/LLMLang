# Ordinary compiled action boundary after a dependency contract edit

**Study** `compiler-invalidation/c2`, Stage 3. **Experiment**
`ORDINARY-COMPILED-ACTION-BOUNDARY-01`. **Baseline**
`0bbc76a77fbe5ed0aae50bbfc78520784130edfa`, exact Draft #1098 head.
The expected production outcome is unsupported native-action reuse.
The ordinary `build_package` translation and compiler work provide the
executed discriminator. r12's downstream Rust work-product cache and
r13's synthetic debug comparison are outside this production claim.

## Exact input and prediction

Use the maintained MCP HTTP client, ordinary publication, exact
`import_package` and `build_package`. Reuse the r3 scalar fixture helper
definitions and r4 C export shape from the baseline. The provider
`action_provider` returns 41 in every version. The fixed public
consumer `action_consumer.api` promises [40,42] and returns a call to the
provider. Hold provider implementation, provided contract, consumer
public interface, C export shape, compiler executable, runtime profile
and optimizer fixed. [Fixture](fixture.json)

Publish three accepted producer/consumer pairs at coordinates 1, 2 and
3. From 1 to 2 change the exact required call premise from [40,41] to
[41,42]. Advance the consumer coordinate and selected provider, update
the call's exact Contract and keep its public guarantee fixed. From 2
to 3 change only a declaration in the provider that no caller or
provider consumes, from `result >= -700` to `result >= -701`. Advance the
coordinates and dependency pin. Reuse the exact caller implementation
and consumed Contract. No-op repeats the exact version 3 build request
on the same catalog with all incumbent artifacts present.

The independent dependency-action oracle has these expected outcomes
for a compiler cache that can admit exact emitted program inputs under
the fixed tool configuration. Version 2 invalidates the baseline
action because a consumed caller input changes. Version 3 keeps the
same lowered computation as version 2, and the exact repeat keeps the
same full request. The unused change is eligible only under an
independently justified projection of the compiler action after
current validation. The exact repeat needs an admissible result at
every required output role. A full snapshot-key law would instead
miss on version 3. The clean arms start without earlier artifacts.
These are reference predictions. A maintained miss or hit requires an
actual lookup/admission observation.

## Run and compare

Use Linux x86-64, `artifact_kind=c_shared`, `runtime_profile=auto`,
`optimize=true`. Use the same maintained Rust driver and normal
verifier environment. Use the Stage 4 prepared daemon binary when its
Git implementation and Cargo lock trees match the pinned baseline.
Require ordinary verification and publication of all paired subjects.
Retain the exact call edge, provider and consumer IDs, body and
dependency records. No invalid or unverified candidate is built.

Collect two predetermined repetitions with independent warm and clean
catalogs. Prime the warm catalog with version 1. Build version 2 in the
warm catalog and in an empty catalog containing only the exact version
2 provider and consumer. Repeat for version 3 with another clean
catalog, then repeat the version 3 request in the warm catalog. First
repetition orders each warm request before its clean mate. Second
repetition reverses each pair order. Collect 12 build attempts total,
90 seconds per ordinary exchange, 10 seconds per native observation,
one seed (37). A retry after a diagnosed tooling failure must be
recorded. No downstream compiler cache or replay wrapper participates.

Collect actual `compiler/rustc` stages emitted by the maintained
daemon's native compiler invocation, their elapsed time, caller wall
time across each build exchange and separate build-verification
events. The compiler stage includes Rust's link work. Exclude
publication, import, source observation and native execution from the
caller build interval. Timing samples describe this host and fixture.
Keep OS cache state uncontrolled and report raw timings.

Observe emitted `package.rs` in the daemon's isolated temp directory
with a read-only polling observer. Retain full captured bytes and
confirm its completeness by observing stable reads during the same
compilation. Record missing source separately. Independently compare
raw ELF and C header bytes against their clean mates before any
normalization. On the repeat retain open descriptors for both
incumbent files to distinguish observed file replacement from inode
recycling. Run a fresh C ABI subprocess and expect exact signed result
41 in every completed case. Save every measured response and actual
compiler-work observation. Recompute action predictions, elapsed
denominators, exact artifact comparisons and refusal counts separately
from the producer. Include altered-evidence controls.

A changed consumed pin with no corresponding source/graph observation,
a different clean/warm artifact, an unaccounted skipped compiler
action, or a changed native result falsifies its corresponding
prediction. Attribute any false hit or avoidable miss only with
maintained lookup evidence. Explain rebuild work separately when the
route lacks native-action admission. No new product, policy,
verification-cache, Rust cache or debugger claim is in scope.
