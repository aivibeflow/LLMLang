# Built-in source operations

This is `builtin` version `0.1.1` for LLMLang `0.1.0.0.0`.
It provides the base native interfaces and the bound [source operations](../../docs/lang.md#native-source-operations)
for sequences, iterators, bytes, text, checked integers, options and results.

Each interface resolves through a binding to a primitive wrapper. The
[function signatures](function_signatures.json) declare the type variables
and admissible operand and result families. The backend specializes the
operation in the caller and records the exact binding as a call obligation.
The source operations are called from LLMLang packages through their
interfaces.
