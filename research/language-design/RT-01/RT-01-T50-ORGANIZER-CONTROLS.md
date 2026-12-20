# RT-01 T50 public organizer-control replay

**Status:** Bounded native experiment for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption), with exact subject evidence relevant to [§1.3.2](../../../PLAN.md#review-and-verification-gates).

The [T50 linked range copy](../../../agent-test-tasks/examples/T50-linked-range-copy.md) requires the verified subject to be the exact loaded routine with its declared mapping and ABI. The existing [linked copy experiment](RT-01-T50-LINKED-COPY.md) verifies sampled addresses, return behavior, and a separate modeled loop proof. The [instruction-step follow-up](RT-01-T50-STEP-CORRESPONDENCE.md) compares decoded step semantics with native observations for the original ELF. This replay asks what a verifier would miss if it checked final bytes alone, and checks the ten [public organizer rows](../../../agent-test-tasks/secret.md#t50-linked-range-copy) directly. Half-open disjoint ranges may touch at an endpoint. A frame describes which memory the computation may access during execution.

The native observer uses guarded anonymous test pages, a small System V assembly caller, and hardware single-step on its own child process. It checks loaded entry bytes against the selected file, records the actual return address at the stack slot, and observes each buffer address and final state. Each reference uses the original 198-byte entry. The changed subjects are local, length-preserving controls in copies of the same ELF, with exact before and after bytes. The observer checks the control's loaded bytes as well. For a changed manifest it recomputes the archived full receipt binding without entering the machine comparison.

```mermaid
flowchart LR
    A["Archived ELF, mapping, proof and source"] --> B["Verify exact receipt identity"]
    B --> C["Observe original loaded entry"]
    P["Pinned organizer row"] --> C
    P --> M["Change only named bytes or map field"]
    M --> J["Reject previous receipt binding"]
    J -->|Changed bytes, deliberate test| V["Observe changed routine"]
    J -->|Changed map| F["Stop before proof composition"]
    C --> R["Compare accesses, final bytes, ABI and progress"]
    V --> R
```

The original and changed bytes have separate execution records. The manifest control is adjudicated by identity without running a misbound entry. Where execution is deliberately observed after rejecting changed bytes, it tests the semantic claim separately.

## Observations

All nine executable reference rows reached the actual return address and completed the caller. They preserved the callee-saved registers and direction-flag obligation and advanced the entry stack pointer by eight bytes. Exact successful reference traces consist of adjacent read and write events for each copied byte in order, with no other buffer access.

| Row | Exact reference or control observation |
| --- | --- |
| T50.01 | Separate inaccessible pointers with length zero produced no buffer events. |
| T50.02 | Copied `ff` between the last bytes of separate pages. Following pages were inaccessible. |
| T50.03 | Same-allocation adjacent ranges copied `80 00 7f` into the final three positions without writing the first three. |
| T50.04 | Copied all 17 bytes from source offset 1 to destination offset 3. The three leading and one trailing `cc` sentinels remained. |
| T50.05 | The changed machine wrote 0 to destination offset 4 and then restored `cc`. The final destination and return matched the reference, while both physical guard writes violated the frame. Guard contents were checked after each store. |
| T50.06 | The changed machine returned with correct bytes and return address, but R12 changed from 23 to 24. The test caller restores its own state after this observation. |
| T50.07 | The changed machine reached the recorded return address while its stack pointer still equaled the routine-entry value. The observer stopped it there. |
| T50.08 | The changed machine shifted both stores by one. The reference ended in `ab cd cc`, and the changed destination was `cc ab cd`. The latter includes a write to destination offset 2 outside the admitted two-byte range. |
| T50.09 | Adding one to the manifest entry mapping retained the ELF digest and changed the complete receipt identity, which also binds the proof and source. The comparison stopped before composition. |
| T50.10 | After the byte read and store, a changed machine transition repeated the same instruction pointer and observed register state. The routine did not return before the bounded monitor stopped it. An unchanged deterministic direct self-transition is the progress counterexample. |

All five changed ELFs fail the old artifact identity and entry-byte binding. The data-only alternative misses rows 05 and 06. Checking the return address without the ABI stack condition misses row 07. A file-only digest cannot detect a changed manifest field. A source termination theorem would also need a machine progress argument before it could exclude row 10. These distinctions matter to LLMLang when attaching proofs to a particular backend artifact. The study supports separate admission checks for bytes, load assumptions, frame, ABI and termination for this fixture. It does not establish a universal machine theorem, validate arbitrary target binaries, or adopt new semantics. The samples are exposed development evidence. Neither a sealed run nor an independent human review was performed.

## Reproduction

Use Linux x86-64 with kernel 6.18.64, CPython 3.12.14, GCC 14.2.0 and GNU objdump 2.44. The [checker](T50-ORGANIZER-CONTROLS-01/check.py), [native observer](T50-ORGANIZER-CONTROLS-01/observer.c), [exact archived ELF](T50-LINKED-COPY-01/generated/copy.elf.gz) and [receipt](T50-ORGANIZER-CONTROLS-01/evidence.json) record the tool and artifact identities, source pin `9c64b7585e120921fb83e6a5d3c59462a16ed801`, exact public-row identities, and measured traces.

```sh
fixture=research/language-design/RT-01/T50-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$(command -v cc)" "$(command -v objdump)" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

The two seed runs returned byte-identical receipts. The diagram was checked against the harness control flow. Hosted rendering was not tested.
