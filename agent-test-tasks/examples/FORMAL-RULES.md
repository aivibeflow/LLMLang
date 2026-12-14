## Submission and replay

Submit the LLMLang change, contracts, regression tests and formal artifacts. Identify the exact typed SPG, observed behavior, dependencies and tool versions. Supply clean replay commands, a valid reachable example and a failing control with its witness. Show that changing a relevant input invalidates the old evidence. Keep assumptions explicit. Report a missing capability, incomplete run or unresolved premise as such. Preserve the full input domain and every requested outcome.

For a TLA+ task, derive the model from the typed SPG, record the projection, bounds and environment, and justify the relation from concrete steps to model actions. Run TLC separately for safety without fairness and for the requested progress claims under their stated assumptions. Include traces or cycles for the negative controls. Distinguish finite exploration, agreement on sampled traces and general proofs.

For a Lean task, supply kernel-replayable proofs for the exact decoded subject and an audit of axioms and dependencies. Include the checked relation between the decoded behavior and the theorem. No proof placeholders or extra assumed conclusions are allowed. For joint tasks show how each relevant concrete transition implements its modeled action under the same observations and assumptions. Explain how internal steps preserve safety and progress.
