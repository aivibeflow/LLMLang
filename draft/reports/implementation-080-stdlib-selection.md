# U126 selected stdlib search

This report records the initial candidate. The subsequent
[application update](implementation-080-stdlib-consumers.md) publishes the
candidate in place and moves the authoring step into current_linux_examples.py.
Use the original revision for the 43-row inventory below.

Base revision `80a6bf66001c2387ad58c5562862cedde4cbe7cf`. The
[replay](../../tools/bootstrap/check_stdlib_search_selection.py) reads the
historical Linux and portable labels and decodes all four current stdlib
archives. It compares signature, public and provided contract, implementation,
body and binding scope, including both alternatives for push_value and
append_bytes. The target wins over a portable binding of the same interface.
Darwin is an archive inspection only.

| Shipped profile | Implementations | Selected | VersionHash |
| --- | ---: | ---: | --- |
| linux-framing | 25 | 25 | `8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918` |
| linux-examples | 43 | 41 | `18fbccda0a2f4c223144aa50397f0948d90263590afcaa12afe0af97680c2438` |
| linux-core | 44 | 42 | `fda3e677bb767ab27d9b95501ff9e922da9f118988ad8070e31b64b6d27fa1b2` |
| darwin | 21 | 21 | `6831691c6ed2f47d0d2e9b5b39b488f43ab0ef19b7e435f14dd7960050e54d41` |

## Role inventory

Each cell gives the selected ImplHash prefix. The generated audit.json
contains the full identities. The first column abbreviates the historical
Linux or portable implementation. A dash indicates no corresponding row.
Of the 42 labeled roles, 41 occur in Linux core and 40 retain their public
contract hash. Matching contract hashes alone do not establish source,
layout, target or implementation equivalence.

| stdlib role | Label | Framing | Examples | Core | Darwin |
| --- | --- | --- | --- | --- | --- |
| File.dispose | c5a8150dd3 | d38325f79e | d38325f79e | d38325f79e | - |
| and_then | c3b1e3b6d4 | - | d1714d5481 | d1714d5481 | d1714d5481 |
| append_byte | 26032c1301 | 2b5ad4c52b | 2b5ad4c52b | 2b5ad4c52b | 2b5ad4c52b |
| append_bytes | b23280508f | c9272f7797 | c9272f7797 | c9272f7797 | c7d2343012 |
| checked_add | 6c62e86fad | - | 5e85968408 | 5e85968408 | 5e85968408 |
| checked_mul | c0440759f7 | - | 39330e8a8a | 39330e8a8a | 39330e8a8a |
| checked_sub | b2e22a1bf6 | - | b5e37518b6 | b5e37518b6 | b5e37518b6 |
| cstring_from_bytes | b4199476d8 | 7b18c96da9 | 7b18c96da9 | 7b18c96da9 | - |
| decimal_digits | 9d5c2d551c | afaf780cb2 | afaf780cb2 | afaf780cb2 | - |
| extend_from_slice | 729888786a | 9293088e72 | 9293088e72 | 9293088e72 | 9293088e72 |
| filter | 1df613ef8e | - | d06f1afad6 | d06f1afad6 | d06f1afad6 |
| first_byte | 92393a1195 | fa38e20e0a | fa38e20e0a | fa38e20e0a | fa38e20e0a |
| io.close | 8508c0c663 | 78d504d04f | 78d504d04f | 78d504d04f | - |
| io.open | 3ee9d60d9b | 99e3f573bb | 99e3f573bb | 99e3f573bb | - |
| io.read | b128be45aa | 90fe191633 | 90fe191633 | 90fe191633 | - |
| io.read_exact | f6b04326d0 | - | - | - | - |
| io.seek | c729fde85a | a008b64fa3 | a008b64fa3 | a008b64fa3 | - |
| io.stderr | 82b274493d | e0e19cbed5 | e0e19cbed5 | e0e19cbed5 | - |
| io.stdin | ec321dcc12 | a1566fb6a0 | a1566fb6a0 | a1566fb6a0 | - |
| io.stdout | 4716a49894 | a881d7c90a | a881d7c90a | a881d7c90a | - |
| io.write | 76aa5e88d1 | e32eed431d | e32eed431d | e32eed431d | - |
| io.write_all | c3b81edff1 | 2c724c22bc | 2c724c22bc | 2c724c22bc | - |
| is_ascii_digit | 47ab10b8cf | - | 64b31dbe44 | 64b31dbe44 | 64b31dbe44 |
| is_empty | eb5fd9f896 | - | 2c44de0739 | 2c44de0739 | 2c44de0739 |
| iter | 9953605990 | - | 5ecd24bdd0 | 5ecd24bdd0 | 5ecd24bdd0 |
| iter_mut | 13d2cafabf | - | a09c356c24 | a09c356c24 | a09c356c24 |
| join | f27ec01958 | - | e2af93e4b2 | 7cbabcff18 | - |
| next | 64af36a1eb | - | 1eda5da52f | 1eda5da52f | 1eda5da52f |
| ok | 0f467c5151 | - | 6e9922db40 | 6e9922db40 | 6e9922db40 |
| position | baa3e89b70 | - | 34f8dc74f4 | 34f8dc74f4 | 34f8dc74f4 |
| position_iter | ea58da5001 | - | - | 98ffd638e8 | 98ffd638e8 |
| push_char | fa1dcbe1e4 | a72c8a407e | a72c8a407e | a72c8a407e | - |
| push_str | a7cedd4328 | dd703f9854 | dd703f9854 | dd703f9854 | - |
| push_value | 9ec49a7e4d | eb4f54d3cf | eb4f54d3cf | eb4f54d3cf | 99ff685409 |
| result_ok | - | 1947213cf3 | 1947213cf3 | 1947213cf3 | - |
| split | ca5e3364ef | - | 2d9ba7bbb0 | 2d9ba7bbb0 | 2d9ba7bbb0 |
| to_owned | a99aa23562 | 164e1cee20 | 164e1cee20 | 164e1cee20 | - |
| to_string | 12fb5c4641 | 8866d0ad47 | 8866d0ad47 | 8866d0ad47 | - |
| to_vec | 5e4ebcf68e | 2586a4057d | 2586a4057d | 2586a4057d | - |
| unsigned_abs | 4719134cf3 | - | 5927db9561 | 5927db9561 | 5927db9561 |
| write_decimal | 7ecf5a08fe | 5805c14dfd | 5805c14dfd | 5805c14dfd | - |
| write_decimal_digits | 45e131cf8d | e2c644de27 | e2c644de27 | e2c644de27 | - |
| zip | 59cf0eff4d | - | cd15f9cc9e | cd15f9cc9e | cd15f9cc9e |

## Verified extension

The application profile lacks position_iter. The only other difference
from Linux core is the incompatible fallible join used by echo. Starting
with the shipped application archive, MCP adds the original search body
with current USize spelling and retains first_observation(value, predicate).
Both searches now use the same checked result type projection in native
signature validation and lowering. Only the two recognized search signatures
receive the fixed Option<u64> projection through this generic path.

* Candidate VersionHash `7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314`
* Search ImplHash `98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4`
* BodyHash `8883edd774538620ce0c6361cb67f0798c43b62e7d5d866ff1d2e8c9aa8951c5`
* Retained contract `8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a`
* builtin `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`
* syscalls `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`

The candidate is committed in isolated MCP stores and restored from clean
Git clones. No maintained example needs this addition today. Hello, echo,
calculator and balance import the 43-row version, and numeric_entry.rs
checks it explicitly. The replay therefore retains the existing products
and does not install a duplicate archive or relax the consumer guard.

The original and_then has an empty contract. It cannot establish the
published single-callback rule. Its current strengthened declaration stays
separate. File read_exact still lacks all-return suffix confinement, release
and isolation evidence. The search exercises no new external premises.
The overall package remains PARTIALLY_VERIFIED and the native build unchecked.

## Focused reproduction

Use a locked release server built with unified-conformance and fresh paths.

```sh
python3 -B tools/bootstrap/check_stdlib_search_selection.py "$SERVER" "$WORK/file" file
python3 -B tools/bootstrap/check_stdlib_search_selection.py "$SERVER" "$WORK/sqlite" sqlite
cmp "$WORK/file/audit.json" "$WORK/sqlite/audit.json"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib checked_iterator_observation -- --ignored
```

The File and SQLite audits matched byte for byte. Each store restored the
shipped core at O0, committed the addition against the application graph,
then imported the candidate into a fresh state for verification and O0/O3
builds. The candidate selects 42 of 44 rows. Both search obligations
(body conformance and public refinement) matched core. Nine rejected edits
per store left the workspace revision unchanged. Two wrong version pins and
a receipt substituting position for position_iter failed per store.

Each of the six Linux witnesses compares both searches for all 256 Boolean
patterns of length eight, copies the returned index and checks callback
count and the next iterator event. A separate non-fused cursor resumes
after an absent event. These observations do not exercise 2^64 pulls.

| Evidence | SHA-256 |
| --- | --- |
| audit.json | `ac60b2ba87af9fc5594cbe230828574b8465048f5be4d42853edad0d4180efd8` |
| Candidate O0 build inputs | `0ebc56320e533c4fdee10be34add40dc73a6396cd2226d7613e2ea4a73be5927` |
| Candidate O3 build inputs | `f6d8dda0fc36b811709fcdafe3cdab20455f8486523dbfe24c63b156f9a0b185` |

One focused Z3 test passed. In addition to the general traversal check and
five first-step counterexamples, the test fixes a symbolic identity prefix
with no earlier hit. Both outcomes at USize::MAX satisfy the generated
conditions. Early None after a miss, an increment by two at MAX minus one
and a shifted hit at MAX each give a counterexample. This checks the
internal traversal after the existing public spelling projection.
