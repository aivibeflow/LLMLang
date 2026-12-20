"""Portable checks for the archived comparison and the new preflight gate."""
import json
from pathlib import Path
import runpy
import unittest

ROOT = Path(__file__).resolve().parents[1] / "research/language-design/RT-01"
SG = ROOT / "SGLANG-PINNED-INFERENCE-01"
XG = ROOT / "XGRAMMAR-PINNED-INFERENCE-01"


def load(path):
    return runpy.run_path(str(path))


class Matcher:
    ended = False

    def accept_token(self, token):
        self.ended = token == 2
        return True

    def is_terminated(self):
        return self.ended


class Model:
    """Toy encoding with a 104-token packet and one required EOS."""
    context = 108

    def __init__(self, packet):
        raw = packet.encode()
        self.pieces = [raw[i:i + 1] for i in range(103)] + [raw[103:]]

    def encode(self, text):
        if text.startswith("{"):
            return [1, *range(3, 107)]
        return [1, *text.encode()]

    def piece(self, previous, token):
        return self.pieces[token - 3]


class TestStagedEdits(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.audit = load(SG / "audit_staged.py")
        cls.oracle, cls.gate, _ = load(XG / "current.py")["load"]()
        fixture = cls.audit["archived"](cls.audit["BAML"], "tasks")
        cls.inputs = fixture["integer_inputs"]
        cls.task = fixture["tasks"][0]
        cls.reference = cls.gate["reference"](cls.task, cls.oracle)

    def certify(self, prompts, matcher=Matcher):
        return self.gate["certify"](self.task, prompts, Model(self.reference), matcher, self.oracle, self.inputs)

    def test_binding_never_crashes_strict_readers(self):
        readers = (self.oracle["parse"], load(ROOT / "OUTLINES-STAGED-TOKENIZER-01/check.py")["parse"],
                   load(ROOT / "BAML-STAGED-PARSER-01/check.py")["strict"])
        for parse in readers:
            self.assertIsNotNone(parse(self.reference))
            for slot in (0, 1):
                for bad in ([], {}, 1, True, None, "invalid"):
                    with self.subTest(reader=parse.__module__, slot=slot, bad=bad):
                        value = json.loads(self.reference)
                        value["stages"][slot]["binding"] = bad
                        self.assertIsNone(parse(json.dumps(value)))

    def test_valid_enum_still_needs_right_binding(self):
        packet = json.loads(self.reference)
        packet["stages"][0]["binding"] = "primary"
        self.assertNotEqual(self.audit["judge"](self.task["id"], json.dumps(packet)), "accepted")

    def test_each_prompt_must_fit_including_eos(self):
        controls = self.certify(["a", "bb", "ccc"])
        self.assertEqual([r["budget"] for r in controls], [107, 106, 105])
        with self.assertRaisesRegex(ValueError, "slot 2"):
            self.certify(["a", "bb", "cccc"])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.certify(["a", "a", "bb"])
        for override in ({"prompt_ids": [1, 42]}, {"budget": 104}):
            with self.assertRaisesRegex(ValueError, "preflight"):
                self.gate["check_attempt"](controls[2], controls[2] | override)

    def test_matcher_must_complete(self):
        class Incomplete(Matcher):
            def is_terminated(self):
                return False

        with self.assertRaisesRegex(ValueError, "completion"):
            self.certify(["a"], Incomplete)

    def test_archived_pairing_and_costs(self):
        result = self.audit["report"]()
        self.assertEqual(result, json.loads((SG / "archived-comparison.json").read_bytes()))
        self.assertIsNone(result["currency_cost_per_accepted_edit"])
        self.assertEqual(len(result["sglang"]["shorter_than_calibrated_path"]), 8)
        self.assertEqual(result["baml"]["generated_minus_strict"]["first"]["draws"], 27)
        self.assertEqual(result["baml"]["all_reply_bytes"], 4033)
        self.assertEqual(result["outlines"]["costs"]["typed"]["examined_tokens"], 111)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            self.audit["paired"]({self.task["id"]: 0})

    def test_missing_slot_wrong_subject_and_stale_input(self):
        archived = self.audit["archived"]
        validate = load(SG / "analyze.py")["validate_pairs"]
        timings = [archived(SG.name, f"timing-{seed}") for seed in (37, 91)]
        for mutation, reason in (("omit", "missing generation"), ("swap", "wrong task"), ("stale", "stale input")):
            with self.subTest(mutation=mutation):
                evidence = archived(SG.name)
                arm = evidence["cases"][self.task["id"]]["fork/free"]
                times = timings
                if mutation == "omit":
                    arm["attempts"].pop()
                elif mutation == "swap":
                    arm["requests"][2]["text"] = arm["requests"][0]["text"]
                else:
                    evidence.update(revision=2, inputs={})
                    times = [r | {"revision": 2} for r in timings]
                with self.assertRaisesRegex(ValueError, reason):
                    validate(evidence, times)

    def test_reject_mixed_runs_duplicate_timing_and_relabelled_failure(self):
        archived = self.audit["archived"]
        evidence = archived(SG.name)
        timings = [archived(SG.name, f"timing-{seed}") for seed in (37, 91)]
        validate = load(SG / "analyze.py")["validate_pairs"]
        validate(evidence, timings)
        with self.assertRaisesRegex(ValueError, "per seed"):
            validate(evidence, timings[:1] * 2)
        with self.assertRaisesRegex(ValueError, "mixed"):
            validate(evidence | {"revision": 2}, timings)
        evidence["cases"][self.task["id"]]["fork/free"]["attempts"][2]["verdict"] = "accepted"
        with self.assertRaisesRegex(ValueError, "verdict"):
            validate(evidence, timings)


if __name__ == "__main__":
    unittest.main()
