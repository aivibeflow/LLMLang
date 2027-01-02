# RT-38 PC99 Page Attribute Table initializer correspondence

**Study** `x64-m3-binary-refinement/c3` and `x64-m1-machine-model/c3` · open

**Experiment** `RT38-PC99-PAT-INITIALIZATION-01` at PR #1090 head
`af25f0f7136a99a19400e43dcc5e7dd8769111d4`

**Protocol** [scope and falsifiers](protocol.json) at
`0bc551e8c561bb30598cf31cab73737f84b17a21`

**Evidence** [raw monitor and exact identities](raw-observation.json) ·
[recomputed result](evidence.json) · [read-only observer syntax](observer-source.json)

## Question and source contract

Does the linked PC99 boot initializer update exactly the Page Attribute
Table fields named by the pinned C source, and does it return before
accessing the register when the CPU lacks PAT support? The PAT is an
eight-entry table of memory types in model-specific register
`IA32_PAT` (`0x277`). Each type field has three bits in one octet.
This operation changes five fields and preserves the other three
fields and the non-type bits.

The exact seL4 17.0.0 source at
`62e345c240a15671484530b4e6e069ce266c28d7` tests CPUID leaf 1,
subleaf 0, EDX bit 16. If present, the source reads the low and high
words of `IA32_PAT`, then sets PA0 to write-back (6), PA1 to
write-through (4), PA2 to uncached (7), PA3 to uncacheable (0), and PA4
to write-combining (1). The remaining fields are preserved. If absent,
the function returns false. The caller checks that return value as
part of ordinary boot. The source files, bitfield layout and numeric
encoding are recorded against pinned Git blobs.

~~~mermaid
flowchart LR
  Check["CPUID 1.0 · EDX bit 16"] -->|Present| Read["Read low and high PAT words"]
  Check -->|Absent| ReturnNo["Return false before PAT MSR access"]
  Read --> Fields["Replace five fields and preserve other bits"]
  Fields --> Write["Write IA32_PAT"]
  Write --> Observe["Read-only emulator PAT observation"]
  Observe --> ReturnYes["Return true and reach existing ring-3 marker"]
~~~

The diagram separates the feature guard, the pure register computation
and the actual state change. The study observes the existing kernel and
inert user probe under Bochs. The read-only debugger command queries the
emulator's saved register value at the selected stops.

## Linked identity and machine observations

The checker extracts the exact `init_pat_msr` and caller-boundary
instruction bytes from the loadable ELF segments. It matches those
bytes and physical instruction addresses to Bochs. The auditor
independently decodes the emitted AND and OR immediates, the lower
word save and reload, the shifts, and the final word combination.
For a stable 64-bit PAT value across the two reads, both the source
and linked expression normalize to

~~~text
new = (old & 0xfffffff8f8f8f8f8) | 0x0000000100070406
~~~

The raw linked AND mask is `0xfffffff8f8fff8f8`. It leaves PA2 in
place before OR forces all three of PA2's bits to 1, making it
equivalent to clearing those bits first. The canonical mask accounts
for every preserved and overwritten bit in the recognized register
sequence. An independent field-by-field source calculation agrees
on all-zero, all-one and 64 single-bit inputs. Controls that change
one encoded type value or clear a reserved bit fail the identity check.

| CPU profile | Observed EDX after CPUID | PAT reads | PAT writes | Kernel result |
| --- | ---: | ---: | ---: | --- |
| Baseline Haswell Bochs | `0xbfebfbff` | 2 | 1 | Returns true and reaches the ring-3 marker |
| Same emulator model with PAT excluded | `0xbfeafbff` | 0 | 0 | Takes the linked refusal and returns false to `init_cpu` |

Both exact stock kernel images agree. Baseline returns
`0x0007040600070406` on both reads. The exact `WRMSR` operand is
`0x0007040100070406`. The independent
`show "cpu0.MSR.pat"` observation reads that value after the
instruction, then again at the inert user marker. Only PA4 differs in
the actual register pair because PA0 through PA3 already contain the
requested values. The exact bit identity covers those fields for
other incoming register values within the stable-read scope.

The PAT-absent CPUID result clears only EDX bit 16 among the sampled
EDX bits. The taken branch reaches the zero return before any
checkpoint on either PAT read or its write. The monitor stops at the
caller's test of the returned zero. This directly observes the
initializer's negative path and leaves the rest of that failed boot
outside the sampled endpoint.

## Reproduction and open work

Use the exact predecessor [boot and XSAVE inputs](../RT-38-SEL4-X64-XSAVE-BOOT.md).
From this directory run:

~~~sh
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B check.py "$archive" "$tree" "$images" "$grub_tools" "$bochs_tools" "$scratch" "/tmp/rt38-pat-$seed.json" || exit 1
done
python3 -B audit.py /tmp/rt38-pat-37.json --images "$images" --compare /tmp/rt38-pat-91.json > /tmp/rt38-pat-evidence.json
cmp evidence.json /tmp/rt38-pat-evidence.json
~~~

The two raw replay records are byte-identical. The auditor rejects
eight altered baseline receipts and four altered refusal receipts per
image. They exercise loaded addresses, the feature bit and branch
result, the return value, MSR identity, repeated read agreement, the
write value and the separate PAT observation.

LLMLang gains a concrete source-to-linked specification for the
selected boot initializer and an exact platform premise for its
success branch. The evidence covers the stock artifacts and a typed
bit transformation over a stable read. Processor cache behavior,
page-entry memory-type selection, interactions with MTRRs, concurrency,
physical observations, and checked translation and linking of an
LLMLang kernel remain separate proof or observation obligations.
