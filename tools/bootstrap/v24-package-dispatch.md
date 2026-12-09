# Authenticate package dispatch in the bound v24 launcher

The saved compiler's legacy command has two independent admission
boundaries. The actual entry d96ac9d1… is stored with x86_64/linux
fields. The old full checker 6f7374de… uses source mode 3 and requires
empty platform fields on that path. The full lowerer 820eee7c… has empty
platform fields, but the launcher caps mode 11 at 98,305 bytes including
its overflow sentinel. The lowerer frame is 125,128 bytes. Increasing
that cap alone is insufficient. The old full lowerer's implementation
dispatch has no arm for either of those current definitions.

The runner authenticates the checked-in v24 package directory, its exact
dependency snapshots and both native bindings. It takes the actual
bound launcher body from the maintained reader and derives an authored
extension using the prior LLMLang-authored scanner. The extended
prototype adds the following operation to the launcher.

    project-v24-module SNAPSHOT PACKAGE IMPL CONTRACT SIGNATURE BUILTIN SYSCALLS STDLIB

Stdin receives the exact eight-field selected
record from the maintained reader. On acceptance stdout contains one
complete Rust definition with the bound compiler's linkage symbol.
Exit 1 is a silent refusal and exit 2 denotes a launcher I/O failure.
The launcher checks the operation, package and ordered dependency
snapshots, reserves a bounded input with a one-byte overflow probe,
and leaves the original command limits intact.

The exercised route admits the exact d74cc35d… field scanner. Body and
signature admission delegate to the existing authored projector. The
launcher adapts the public definition name to the package linkage
symbol. The checker is linked with the full lowerer regenerated live
by the pinned standalone authored producer. The new field scanner is
then obtained through the measured compiler, replaces the corresponding
definition, and is linked into another executable. No package definition
is filled from the Stage 0 compiler. Previous regenerated definitions and
declared runtime dependencies come from the earlier closure proof.

The exact selected-row policy for the remaining package is a separate
authored provider. Its handoff is the same operation, frame and
linkage-definition contract. The field proof intentionally refuses the
own entry, full lowerer and other rows on this command until that provider
is linked. The entry extension receives the actual v24 package as
input. It has a separate authored-body identity from the stored entry.
The strict two-generation runner accepts the new operation's complete
pin list and requires live emission and linkage of all 32 definitions
before reporting success.

## Reproduce the field proof

Use the input directories from the [two-stage proof](v24-two-stage.md).
NATIVE contains the recreated authored O0 and O3 full-lowerer executables
and their receipt.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_package_dispatch \
      --previous "$previous" --closure "$closure" --bundle "$bundle" \
      --captures "$captures" --native "$native" --reader "$reader" \
      --rustc "$rustc" --linker "$linker" --output "$output"

The probe compares exact emitted Rust across levels, checks the linked
field definition's omission, and runs the 27 established runtime
cases. It checks refusals for the wrong operation, snapshot, dependency
order, package and function pins, unsupported rows, truncation, overflow
and a same-pin mutation of the field scanner body.

## Recorded result

Both optimization levels emitted the same package Rust and linked
the field definition. Both passed all 27 runtime cases, rejected
all 13 dispatch negatives, and failed the field omission for E0425.
The 15 shared controls passed. The strict-gate preflight still
reported incomplete regeneration.

- Authenticated selected frame SHA-256 5987edafe42b1a0dce0c024c823f0976561c4068546bf57482aaa149e0f233f5
- Emitted field definition SHA-256 c76a15eeac86975ac3267453e1b3fa3a47b667e6ece5a766f1f24eee736c842f
- Complete linked Rust SHA-256 4b729b9f319095c0338a70f559637fe71322a71eaed0366d376aef975884d65c
- Local proof receipt SHA-256 cd8ea172bafd0a01581443fdf34a97c8e9497ac32bf704541cbd08d496a8b083
