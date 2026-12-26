# RT-35 maintained selection-to-publication boundary

**Study:** `provider-selection-races/c2`. **Experiment:**
`RT35-MAINTAINED-SELECTION-BOUNDARY-01`.
**Disposition:** scoped maintained interface evidence; c2 remains open.
No automatic selection policy was added or emulated.

The registered [protocol](protocol.json) and [checker](check.py) were
first published at [`23c12da801584986dbbaa517bf691230775c98fa`](https://github.com/aivibeflow/LLMLang/commit/23c12da801584986dbbaa517bf691230775c98fa).
Source-only preparation found that three explicit authoring operations
use a separate schema helper; both forms, and daemon cleanup, were
pinned at [`7e9801f251d25666084b8d5d6f2e0f03fe6dda75`](https://github.com/aivibeflow/LLMLang/commit/7e9801f251d25666084b8d5d6f2e0f03fe6dda75)
before either live sample. The exact compared sources are
[main `153976c6`](https://github.com/aivibeflow/LLMLang/tree/153976c60f209f761da543f3a8b7e3e3760287f9)
and the [#1090 research tree `b617cd30`](https://github.com/aivibeflow/LLMLang/tree/b617cd30bd2c407cb17679585d8855d7b9f540eb).
The ordinary server was built from the latter with its locked Rust
dependencies. A Git diff found no changes between the pins in the server
and library source/build inputs relevant to this experiment.

## Existing effect and the current missing edge

The [earlier pinned experiment](../RT-35-PROVIDER-POLICY-ADAPTER.md)
compared exact-revision exhaustive resolution, an explicitly retained
version, and a candidate-only **research client**. Its unique, tied and
incompatible active rows produced six ordinary checked publications and
three holds across nine cases. The client synthesized explicit authoring
operations. The fact that an explicitly chosen exact binding can be
published after review does not turn the candidate-only strategy into
an ordinary server operation. The other [author-directed study](../RT-35-PROVIDER-AUTHORED-REBINDS.md)
already measures a fresh explicit author choice and recorded refusal
preconditions. This census does not repeat either experiment.

| Ordinary boundary | Maintained request and consequence |
| --- | --- |
| Discovery | `find_functions_by_parameter_types` requires a retained snapshot or a current workspace with expected revision. Its other inputs are parameters, target, limit and cursor. The result is a candidate list, not write authority or a binding. The server's target selector gives an exact match priority; two equally specific single-axis providers are ambiguous, and the public discovery listing omits a winner for that row. |
| Explicit authoring | `apply_change_set` takes an exact workspace revision and guarded operations. For a binding, the **caller** supplies the interface, implementation and expected previous implementation for the target row. It does not execute the policy that chose the implementation. |
| Checked publication | `commit_workspace` requires an exact workspace revision and verifies the staged selection against that revision's contract. Its options do not contain a selection policy or candidate refresh request. |

```mermaid
flowchart LR
  S["Immutable snapshot or current draft revision"] --> D["Read-only candidate discovery"]
  D --> C["Caller chooses an explicit implementation"]
  C --> B["Guarded binding authoring"]
  B --> P["Checked revision publication"]
```

The report distinguishes the caller's choice from the maintained checks.
The ordinary API exposes these steps separately, not an automatic
selection-to-publication action. Absence here is scoped to this
daemon profile and source scope, not a negative claim about plugins,
remote deployments or other revisions.

## Observation and independent check

Two fresh in-memory daemon sessions returned identical `tools/list`
and control outcomes. All ten advertised names match an independent
enumeration of the pinned Rust dispatch match arms. All 19 authoring
operation schemas match the separate source inventory of both schema
constructors. `bind` requires the exact authored interface,
implementation and prior-row expectation; only target axes are
optional. No inspected tool accepts a selection policy as input to
publication. Both controls reported zero matches on an empty scope;
the workspace revision was 0 before and after and the inspected SPG
was unchanged. The fresh executable digest is
`1cf0d34df76c22dcd26e5df9203e8a69775f0a340cdc0cc9c1ed5d8567d905b1`.

The full [receipt](evidence.json) retains the advertised schemas,
independently enumerated dispatch and authoring-operation names, source
and daemon hashes, and the control result. It contains no private
workspace identifiers or daemon credentials. Only the scratch package
creation mutates state. The control is not a provider-selection or
publication race. No new policy experiment or model-guided binding was
submitted.

## Smallest remaining discriminator

If a maintained policy operation becomes an admitted research subject,
register its contract before running the same legitimate interleavings.
The operation must keep the existing revision, row and public-contract
checks; a stale candidate is not authorization. Freeze the two
eligible competing target rows, a retained original selection and three
active edits with unique, ambiguous and incompatible outcomes. Have the
independent oracle enumerate the actual active rows, then observe the
maintained action or refusal for each configured policy. Bind each
observation to the request's revision, exact target, old/new binding
identity, public-refinement outcome and immutable retained snapshot.
Do not infer the action from a discovery result or from a research
client's explicit write instead. Pending decisions about an advisory-only
model or an admitted writer remain outside this census.

## Reproduce

With both pinned commits and an exact checkout of `b617cd30` in
`$SRC`, use Rust 1.85.1, Cargo's locked path and CPython on Linux x86-64.

```sh
CARGO_TARGET_DIR="$WORK/target" cargo build --locked \
  --manifest-path "$SRC/draft/build/server/Cargo.toml" --bin llmlang-server
d=research/semantic-representation/RT-35/MAINTAINED-SELECTION-BOUNDARY-01
python3 -B "$d/check.py" "$SRC" "$WORK/target/debug/llmlang-server" \
  "$d/protocol.json" > "$WORK/selection-boundary.json"
```

The first locked build exhausted temporary disk space before a daemon
started. An offline retry with the same lock and inputs succeeded.
The control ran on CPython 3.12.16. The two fresh control sessions must
agree in one run. To compare receipts across builds, ignore only the
binary digest with `jq -S 'del(.daemon_sha256)'` on both files. The executable's
exact digest is provenance and may differ across rebuild paths. No
external evaluator, production change or CI result is asserted.
