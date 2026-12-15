import copy
import unittest

from check_syscall_projections import (
    PACKAGES, SCHEMA, boundary_hashes, candidate_catalog, canonical_identity, check_candidates,
    check_closure, check_row, check_version, digest, expected_closure, load_registry, read,
    selected_manifest, unique,
)


class SyscallProjectionChecks(unittest.TestCase):
    def setUp(self):
        self.function = {"arch": "x86_64", "os": "linux", "functionSignatureHash": "s",
                         "providedContractHash": "c"}
        self.entry = {"syscall": "read", "provided_contract_hash": "c", "outcome": {"kind": "byte_count"}}
        projection = {"number_operand": 0, "call": {"qualified_interface": "builtin.syscall"},
                      "transfer": {"kind": "return"}, "words": [{"kind": "zero"}] * 6}
        self.row = {"projection": projection, "projection_digest": digest([SCHEMA, projection]),
                    "name": "read", "number": 0, "mode": "ordinary", "signature": "s",
                    "contract": "c", "outcome_class": "byte_count", "outcome_digest": digest(self.entry["outcome"])}

    def test_zero_number_and_unique_keys(self):
        check_row(SCHEMA, self.function, self.entry, "syscalls.read", self.row)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            unique([("impl", self.row), ("impl", self.row)])

    def test_wrong_boundary_is_refused_even_with_a_recomputed_digest(self):
        for key, changed in (("transfer", {"kind": "shared_stack_child"}), ("number_operand", 1),
                             ("words", []), ("call", {"qualified_interface": "builtin.trap"})):
            with self.subTest(key=key):
                row = copy.deepcopy(self.row)
                row["projection"][key] = changed
                row["projection_digest"] = digest([SCHEMA, row["projection"]])
                with self.assertRaises(ValueError):
                    check_row(SCHEMA, self.function, self.entry, "syscalls.read", row)

    def test_vfork_cannot_be_ordinary_or_bound(self):
        self.entry.update(syscall="vfork", number=58, outcome={
            "kind": "dedicated_continuation", "mode": {"kind": "shared_stack_child"}})
        self.row.update(name="vfork", mode="vfork", number=58, outcome_class="dedicated_continuation",
                        outcome_digest=digest(self.entry["outcome"]))
        body = self.row["projection"]
        body["number_operand"] = 58
        self.row["projection_digest"] = digest([SCHEMA, body])
        with self.assertRaisesRegex(ValueError, "continuation"):
            check_row(SCHEMA, self.function, self.entry, None, self.row)
        body["transfer"] = {"kind": "shared_stack_child"}
        self.row["projection_digest"] = digest([SCHEMA, body])
        with self.assertRaisesRegex(ValueError, "binding"):
            check_row(SCHEMA, self.function, self.entry, "syscalls.vfork", self.row)
        check_row(SCHEMA, self.function, self.entry, None, self.row)

    def test_domain_separation_and_target_scope(self):
        function = dict(self.function, functionSignatureHash="01" * 32, providedContractHash="ab" * 32)
        projection = self.row["projection"]
        # Fixed compact JSON preimages with a NUL after each versioned domain.
        scoped = canonical_identity(function, projection)
        self.assertEqual(scoped, {
            "body_hash": "8d328389342b941df5dbad36d625d990a2ba2e2706c8b4640dde5190d8e31f37",
            "impl_hash": "01a91295e71f0bcaf19306949b3300a965007832712693426e17afccecd35093",
        })
        portable = canonical_identity(dict(function, arch="", os=""), projection)
        self.assertEqual(portable["body_hash"], scoped["body_hash"])
        self.assertEqual(portable["impl_hash"], "61b2813280e3a210986545dc99f66a5f013ae042d3f497174154a75b529d8455")
        with self.assertRaisesRegex(ValueError, "adapter kind"):
            canonical_identity(function, dict(projection, kind="other"))

    def test_candidate_coverage_and_pins_are_exact(self):
        rows = {"first": self.row, "second": dict(self.row, projection=dict(self.row["projection"], number_operand=1))}
        functions = dict.fromkeys(rows, self.function)
        pairs = {k: canonical_identity(functions[k], row["projection"]) for k, row in rows.items()}
        selected = {"builtin.syscall": "selected", "builtin.trap": "trap"}
        registry = {"wrappers": dict.fromkeys(rows, self.entry), "legacy_builtin_implementations": {}}
        candidate = digest(candidate_catalog(registry, pairs, selected))
        check_candidates(rows, functions, registry, selected, pairs, candidate)
        first = pairs["first"]
        for invalid in (
            None, {"first": first}, dict(pairs, extra=first), dict(pairs, second=first),
            dict(pairs, first=dict(first, impl_hash="first")),
            dict(pairs, first=dict(first, body_hash=first["body_hash"].upper())),
            dict(pairs, first=dict(first, extra=True)),
        ):
            with self.assertRaises(ValueError):
                check_candidates(rows, functions, registry, selected, invalid, candidate)
        with self.assertRaisesRegex(ValueError, "catalog digest"):
            check_candidates(rows, functions, registry, selected, pairs, digest(registry))

    def test_catalog_rekeys_the_signal_trap_and_removes_legacy_pins(self):
        entry = {"number": 15, "primitive_implementation_hash": "prior",
                 "outcome": {"mode": {"kind": "restore_signal_context", "trap_implementation_hash": "old"}}}
        registry = {"kernel_commit": "pinned", "legacy_builtin_implementations": {"old": "legacy"},
                    "wrappers": {"old_signal": entry}}
        original = copy.deepcopy(registry)
        selected = {"builtin.syscall": "new_syscall", "builtin.trap": "new_trap"}
        pairs = {"old_signal": {"impl_hash": "new_signal"}}
        self.assertEqual(digest(candidate_catalog(registry, pairs, selected)), digest({
            "kernel_commit": "pinned", "legacy_builtin_implementations": {},
            "wrappers": {"new_signal": {"number": 15, "primitive_implementation_hash": "new_syscall",
                "outcome": {"mode": {"kind": "restore_signal_context", "trap_implementation_hash": "new_trap"}}}},
        }))
        self.assertEqual(registry, original)


class ProviderClosureChecks(unittest.TestCase):
    """A two-edge restorer exercises the Linux binding and the portable trap."""

    def setUp(self):
        source = "b3922babfa59d46d5c4347f8b3b4b39e5db59f4b031884e4314cf4350aa1c13a"
        self.caller = "8bf41d3e2eff24e840cf5345c460e5a99bd54c4697cee49109411a3e6442e7f6"
        self.trap = "211017b738173b852d702f73b7b2626c5e0acbea3a37d408198be12f49d7f8a2"
        self.syscall = "e3c9d23388e08591ec4af8186df904c732a83615109c4e58a6d87382353f1de9"
        self.calls = [r for r in read(PACKAGES / "syscalls" / "verification_obligations.json")
                      if r["kind"] == "call_compatibility" and r["callerImplHash"] == source]
        contract = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
        self.call = {
            "qualified_interface": "builtin.syscall", "package_slot": "builtin", "required_contract_hash": contract,
            "function_signature_hash": "f25f884f1ea8763b2063b3aa3678ad720181573072c82d567d9abc3057ad7005",
            "required_interface_hash": "7eedccf0ddc53e192f85acb15bceb23804c7ac48b157252d9bdbd3e0b5826aff",
        }
        trap = {
            "qualified_interface": "builtin.trap", "package_slot": "builtin", "required_contract_hash": contract,
            "function_signature_hash": "67794dc3f92b5bfd0be9780ae6796e04eeeb621090d64fa0551deba9965a8de3",
            "required_interface_hash": "bade2269c9d12db483a36295cf56f9864b34f66e8fbfe33777a5e12b08acaeb7",
        }
        self.report = {
            "canonical_identities": {source: {"impl_hash": self.caller}},
            "provider_version": "9f1f194d19b5acc849bc022326bd5ff6210c6e05c0633f99658793235d217264",
            "selected_implementations": {"builtin.syscall": self.syscall, "builtin.trap": self.trap},
            "rows": {source: {"name": "rt_sigreturn", "contract": contract,
                              "projection": {"call": self.call, "transfer": {"on_return": trap}}}},
        }
        self.closure = expected_closure(self.report, self.calls)
        self.report["provider_closure"] = self.closure

    def test_exact_contexts_and_primitive_callers(self):
        self.assertEqual(check_closure(self.report, self.calls), 2)
        self.assertEqual(self.closure["primitive_callers"], {self.syscall: [self.caller], self.trap: [self.caller]})
        self.assertEqual(set(self.closure["obligations"]), {
            "9cb9b2aff5d2dc8fb5e38e0dd3635fb3e32c1d940d0e0b7b2cc42e42bd6f8d4e",
            "7f631f158792a2bb53a99834af6573a97758e872ed7eedd5490f0a1a90a211fc",
        })

    def test_stale_original_missing_duplicate_or_extra_edges_are_refused(self):
        bad = dict(self.calls[0], verificationContextHash="00" * 32)
        for calls in (self.calls[1:], self.calls + self.calls, [bad, self.calls[1]],
                      self.calls + [dict(self.calls[0], callerImplHash="00" * 32)]):
            with self.assertRaises(ValueError):
                check_closure(self.report, calls)

    def test_stale_version_or_prototype_and_unexpected_callers_are_refused(self):
        with self.assertRaisesRegex(ValueError, "provider closure"):
            check_closure(dict(self.report, provider_version="00" * 32), self.calls)
        self.closure["primitive_callers"][self.trap] = ["00" * 32]
        with self.assertRaisesRegex(ValueError, "provider closure"):
            check_closure(self.report, self.calls)
        self.call["required_interface_hash"] = "00" * 32
        with self.assertRaisesRegex(ValueError, "retained prototype"):
            check_closure(self.report, self.calls)

    def test_missing_extra_or_altered_closure_records_are_refused(self):
        for invalid in (None, {}, dict(self.closure, extra=True), dict(self.closure, obligations={})):
            with self.assertRaisesRegex(ValueError, "provider closure"):
                check_closure(dict(self.report, provider_closure=invalid), self.calls)
        next(iter(self.closure["obligations"].values()))["caller_impl_hash"] = "00" * 32
        with self.assertRaisesRegex(ValueError, "mismatch in obligations"):
            check_closure(self.report, self.calls)

    def test_rehashing_a_changed_obligation_does_not_restore_equivalence(self):
        obligations = self.closure["obligations"]
        _, row = obligations.popitem()
        del row["obligation_hash"]
        row["verification_context_hash"] = "00" * 32
        key = digest(["llmlang-verification-obligation/v1", row])
        obligations[key] = dict(row, obligation_hash=key)
        with self.assertRaisesRegex(ValueError, "provider closure"):
            check_closure(self.report, self.calls)

    def restorer_selection(self):
        source, = self.report["rows"]
        row = self.report["rows"][source]
        row["mode"] = row["name"]
        registry = load_registry()
        registry["wrappers"] = {source: registry["wrappers"][source]}
        catalog = candidate_catalog(registry, self.report["canonical_identities"],
                                    self.report["selected_implementations"])
        package = PACKAGES / "syscalls"
        rule, = (r for r in read(package / "contract_rules.json")
                 if r["predicate"]["syscallBoundary"]["implementationHash"] == source)
        contracts = [c for c in read(package / "contracts.json")
                     if c["contractHash"] in (row["contract"], rule["contractHash"])]
        tables = {"manifest": read(package / "manifest.json"), "contract_rules": [rule],
                  "contracts": contracts, "bindings": [], "interfaces": []}
        return tables, registry, catalog

    def test_unbound_restorer_has_a_boundary_root_and_two_retained_interfaces(self):
        tables, registry, catalog = self.restorer_selection()
        pair = boundary_hashes(tables["manifest"], catalog)[self.caller]
        self.assertEqual(pair, {
            "rule_hash": "b6d49514c3d264193e3ba87afa191fafbbbc725cd1a4590e2aadbb376ffa3e9f",
            "contract_hash": "8578ae1db75e9513a48e214b6e6a45aa35b41e79df4d5417a58174459860885a",
        })
        projection = selected_manifest(self.report, tables.__getitem__, registry, catalog)
        self.assertEqual(projection["roots"], [{"kind": "contract_request", "contract_hash": pair["contract_hash"]}])
        self.assertEqual(projection["implementations"], [self.caller])
        self.assertEqual(projection["bindings"], [])
        self.assertEqual(len(projection["interfaces"]), 2)
        self.assertEqual(projection["imports"], [{"library": "builtin", "type": "native_package"}])
        version = digest(projection, domain="llmlang-selected-publication/v1")
        self.report["provider_version"] = "33" * 32
        check_version(version, selected_manifest(self.report, tables.__getitem__, registry, catalog))
        for field in ("roots", "interfaces", "contract_requests", "imports"):
            with self.subTest(field=field), self.assertRaisesRegex(ValueError, "VersionHash"):
                check_version(version, dict(projection, **{field: []}))
        tables["contracts"][0]["userRequestTexts"] = ["beta", " alpha", "beta"]
        changed = selected_manifest(self.report, tables.__getitem__, registry, catalog)
        self.assertIn([" alpha", "beta"], [r["user_request_texts"] for r in changed["contract_requests"]])
        with self.assertRaisesRegex(ValueError, "VersionHash"):
            check_version(version, changed)

    def test_historical_membership_and_rule_identity_cannot_be_substituted(self):
        tables, registry, catalog = self.restorer_selection()
        tables["contracts"].pop()
        with self.assertRaisesRegex(ValueError, "contract membership"):
            selected_manifest(self.report, tables.__getitem__, registry, catalog)
        tables["contract_rules"][0]["ruleHash"] = "ab" * 32
        with self.assertRaisesRegex(ValueError, "rule or contract identity"):
            selected_manifest(self.report, tables.__getitem__, registry, catalog)
