# Typed construction and publication with two read-only owners

**Study:** `synthesis-specification-space/c2`. **Experiment:** CONSTRUCTION-PUBLICATION-01.
**Disposition:** Scoped native discriminators; whole-language criterion remains open.
**Baseline:** `f7f904ee133a1664c6e2e9a5f23247bf0cc93f17`. **Decision:** None.

## Exact option join

The [residual matrix](RESIDUAL-LANGUAGE-VECTORS.md) leaves **Value construction and initialization invariants** without a new bounded join. The [option matrix](../RESEARCH-OPTION-MATRIX-01.md#3-normalized-decisions) distinguishes complete aggregates (IN-A), recursive default construction (IN-B), controlled definite initialization (IN-C), and validated builder/finalization (IN-D). [Scenario 68](../../language-design/RT-04/RESEARCH-SCENARIO-68-VALUE-CONSTRUCTION-AND-INITIALIZATION.md) provides the original fallible construction discriminator.

Use one typed subject in both [Rust](CONSTRUCTION-PUBLICATION-01/constructor.rs) and [C17](CONSTRUCTION-PUBLICATION-01/constructor.c): a record with a byte count and two distinct read-only descriptors, each opened on the same one-byte file. The externally observed projection is ordered opens, publication or refusal, ordered closes, exit result and original file bytes. C uses explicit releases; Rust uses resource destructors for partial exits and explicitly drops the completed local record before returning an integer status. The injected exits occur after successful opens; they do not simulate an OS open failure. The [versioned owner wire study](VERSIONED-OWNED-WIRE-SPECIFICATION.md) already compares old/new opaque outcomes across an ABI; here both resources stay local, no wire/ABI is involved, and the disputed question is publication before establishing the value invariant.

The [predeclared protocol](CONSTRUCTION-PUBLICATION-01/protocol.json) was published at `e3cb63141968cf3da9aa1a59462f78f463c2a2da`. The fixture bytes, runner and separate decision-table audit were read back at `4114b2c614388e879bf7e6ed018427fdc33f855e` before the native run.

| Option | Executed witness or reason unmeasured |
| --- | --- |
| IN-A — Complete fields | `complete` constructs and publishes the record only after both leases are present, without a numerical guard. It is a valid shape, not necessarily a valid domain value. |
| IN-C — Controlled initialization and no early escape | Matched partial-failure controls test the shared definite-initialization projection: no publication after one or two acquired fields if initialization is stopped. No callback, escape analysis or language enforcement is inferred; those variants are unmeasured. |
| IN-D — Validated finalization | `validated` runs the count guard after both leases are acquired and before any published record. This tests runtime sequencing, not a mechanically verified typestate API. |
| IN-B, recursively defaulted construction | No recursive aggregate or zero resource owner here. Permitting count zero is a deliberate **domain** change, not execution of IN-B. |
| Other unwinding, concurrency and evolution families | No panic, async cancellation, foreign ABI or concurrent publisher. These possibilities are excluded from the finite observation, not rejected by synthesis. |

~~~mermaid
flowchart LR
    A["Open A"] --> B["Open B"]
    A -->|Early return A| CA["Close A; no publication"]
    B -->|Early return B| CB["Close B then A; no publication"]
    B --> C["Complete fields"]
    C --> D["Optional domain finalizer"]
    D -->|Admitted| P["Publish count; close B then A"]
    D -->|Refused| N["Close B then A; no publication"]
~~~

## Matched outcomes

There are 80 observations: two compilers × two optimization profiles × two policies × two domains × five cases. All 20 exact ordered-outcome groups agree across languages and profiles (four executions per group). File bytes are unchanged in every execution. The leases are real: the fixtures ensure descriptors are distinct while live, and emit a close event only after the descriptor check in that process. For Rust the descriptor check is a failed read_link of its /proc/self/fd entry, not an errno-specific close test. The checker observes the reported process events, not process-wide resource use or foreign callback behavior.

| Input | Complete, both domains | Validated with 1…8 | Validated with 0…8 |
| --- | --- | --- | --- |
| Count 3 | Publish 3 | Publish 3 | Publish 3 |
| Count 0 | Publish 0 | Refuse | Publish 0 |
| Count 9 | Publish 9 | Refuse | Refuse |
| Exit after A | Close only A; no publication | Same | Same |
| Exit after B | Close B then A; no publication | Same | Same |

There are 12 out-of-domain publications in the complete arm and zero in the validated arm. This is a concrete failure of the implication **all fields initialized ⇒ safe domain publication**. The control reverses the zero result with no change to record shape, resource order, compiler or optimization. Count 9 still fails the wider rule. The validated arm and the complete arm are observationally equivalent for the in-domain count 3 and both partial-failure cases, not over the entire family.

The independent audit constructs a decision table, compares exact stdout and exit, checks the roster and unchanged fixture bytes, and distinguishes complete publication from a pre-publication refusal. [Raw data](CONSTRUCTION-PUBLICATION-01/raw.json) bind original executable digests, compiler versions, source files and each observed row. [Audit receipt](CONSTRUCTION-PUBLICATION-01/evidence.json) records both observation and semantic-domain totals. This is a categorical outcome, not a latency, failure-rate, or capacity estimate.

## Reproduce and limits

Run on Linux x86-64 with readable `/proc/self/fd`, CPython 3.12.16, rustc 1.85.1 and GCC 14.2.0. The independent audit evaluates the stored receipt without either compiler:

```sh
study=research/research-management/planning-and-synthesis/CONSTRUCTION-PUBLICATION-01
out=$(mktemp -d)
python3 -B "$study/run.py" --rustc "$SYNTH_RUSTC" > "$out/raw.json"
python3 -B "$study/audit.py" "$study/protocol.json" "$out/raw.json" |
  cmp "$study/evidence.json" -
python3 -B "$study/audit.py" "$study/protocol.json" "$study/raw.json" |
  cmp "$study/evidence.json" -
```

This adds one bounded residual family, not one of 27 fully settled decisions. The next discriminating LLMLang experiment would freeze the same typed subject and its exact public factory relation before authoring, show a supported ordinary path for affine cleanup after the second acquisition, and distinguish contract refusal from lack of compiler support. Keep owner-bearing failure, explicit default policies and escaped partial state separate. No product change, per-provider cost, theorem or ranking follows.
