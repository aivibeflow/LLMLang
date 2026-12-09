# Port synchronous file I/O to LLMLang

The migration targets the seven public operations and the synchronous Linux x86-64 behavior specified by [ADR-060](draft/adr/060-stdlib-io-sync-files.md). The new implementation uses ordinary LLMLang function bodies and the existing Linux syscall interfaces. Keep published package versions usable during and after the migration.

1. Separate call-site safety from local unsafe operations. Canonically encode a function's call-safety policy in its signature. An audited safe wrapper may use unsafe operations inside a local unsafe block. Validate public binding compatibility and keep the meaning of older signatures and package hashes. Confirm that safe cleanup can call a Linux wrapper locally while an unguarded raw call fails.
2. Represent resource authority in contracts. Issue a fresh affine capability on a trusted successful acquisition. Bind it to the resource identity and descriptor. Transfer it with the owner, lend access for the duration of a borrow, and consume it on the close outcomes defined by the platform. Reading the descriptor number conveys no authority. The compiler must reject manufacture, duplication, and substitution of the live capability through literals, aliases, moves, or foreign boundaries. Check the error path after acquisition, early exits, and implicit cleanup. A bounded first implementation can use a compiler-enforced nominal affine capability with a trusted acquisition boundary. General proofs of ghost capability transitions require a verifier model.
3. Resolve resource structures through exact package and target selections. Support structure references nested in results and borrows, keep exact resolved pins in the admitted build, and check that all operations use the same selected revision. Reuse existing version and target rules for providers. Keep published type and function identities compatible.
4. Identify and supply the common ABI operations needed by the file implementation. Derive pointers and lengths from live slices, construct a NUL-terminated path, and pass correctly laid out writable storage to metadata syscalls. Validate buffer lifetimes and result bounds. Preserve the raw Linux return domain until translation at the public API boundary.
5. Implement Linux regular-file operations as LLMLang package bodies. Implement `open`, `read`, `write`, `seek`, `close`, `read_exact`, and `write_all` with the public result categories and progress semantics. Attach `cleanup` to the owning structure. Explicit close takes the capability before attempting the syscall, reports its result, and leaves cleanup with an empty state. A failed operation after acquisition closes the descriptor before returning.
6. Verify public parity before cutting over. Import and build the package, exercise its ordinary LLMLang callers, and compare the seven operations against the public contract. Cover access and creation modes, nonregular files, partial transfers, interruption, EOF, seek, error normalization, and automatic and explicit close. Test rejection of forged ownership, mutation of protected state, and reuse after move. Keep legacy primitive lowering for historical package versions and ensure the new package closure reaches only the common syscall boundary.

The checked-in [0.9.1 package](draft/packages/stdlib/README.md) contains the
Linux source implementation. The compiler enforces its descriptor capability
when constructing, moving, borrowing, and releasing an owner. The [resource
contract decision](draft/adr/063-structure-cleanup.md) records the first
profile and verification boundary. Version 0.9.1 stores its public enums and
immutable literals through the package constants table. The archived
compatibility representation remains recoverable from Git history. Formal
proof of arbitrary resource transitions and implicit cleanup remains open.

The [single-owner cleanup obligation](draft/build/server/tests/structure_cleanup_target.py)
checks explicit scalar transitions for one abstract owner. Every exit
requires an empty owner. The model permits one release attempt after
successful acquisition and zero after failed acquisition, regardless
of the explicit close result. The verifier rejects retained ownership
on a failed-close return and double release on a successful-close
path. The native scope-exit lowering still needs to establish the
same transitions for a real owner. Syscall effects remain trusted.
