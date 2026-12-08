# Audit the unified captured-package proof

This read-only audit verifies the published unified suite at
`675e644e0f5aa1ae55420be05a040ac0f3e152fe` and its pinned receipt.
It uses the original proof directory and the saved live producer and
launcher captures. The package declarations and process contracts are
read from their pinned Git revision and compared with the saved copies.

For each of the four configurations, the receipt must name the same
launcher path and ELF hash for the three package invocations. The audit
requires the exact 5 Hello World, 9 Echo, and 27 Calculator case IDs,
each once, and checks byte-level argv, stdin, captured stdout, stderr,
and exit status. Output sent to the broken-pipe and full sinks uses the
checked-in contract's stream expectations and the observed status.
Each complete emitted Rust file must match its upstream proof and the
other three configurations.

The auditor checks the preserved producer and launcher source prefixes
against the older captures. It binds each regenerated module to its
recorded producer, authenticated SPG input digest, upstream module
digest, and exact namespace span in the launcher Rust. It checks the
compiler ELF, the recorded link command and the pinned stdio archive
separately. The audit includes four in-memory negative controls for
mixed compiler hash, mixed compiler path, omitted case and duplicate
case.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.unified_cycle_audit \
  --checkout "$PWD" --proof-directory "$proof" --captures "$captures" \
  --cycle-receipt "$cycle_receipt" --native-receipt "$native_receipt" \
  --hello-receipt "$hello_receipt" --echo-receipt "$echo_receipt" \
  --calculator-receipt "$calculator_receipt" --replay
```

With `--replay` the auditor reruns the twelve recorded module
projections, twelve package invocations and 164 program cases using the
captured ELFs. It compares the streams and generated Rust with the
receipt and saved bytes. Hello and Echo have recorded retained-native
replays in the original proof. Calculator uses the historical pinned
native baseline. The audit replays the captured compiled Calculator
programs against that receipt. Native Calculator replay and
clean-checkout lineage remain separate. This command needs no compiler
build or daemon.
