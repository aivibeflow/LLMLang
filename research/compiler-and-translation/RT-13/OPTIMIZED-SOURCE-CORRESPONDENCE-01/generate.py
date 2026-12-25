"""Produce exact statement inputs from the SPG and ELF observations."""

import json


def emit(selected):
    lines = []

    def theorem(name, statement, proof="decide +kernel"):
        lines.extend([f"theorem {name} : {statement} := by {proof}", f"#print axioms {name}"])

    for k, entry in sorted(selected.items()):
        lines.append(f"def body_{k} := " + json.dumps(entry["body"]))
        for profile in ["3", "s"]:
            name = k + "_" + profile
            lines.append(f"def code_{name} : Bytes := " + str(list(bytes.fromhex(entry["code"][profile]))))
            if entry["package"] == "ordered_checks":
                theorem(
                    "same_" + name,
                    f"∀ m n z : Bool, machine code_{name} m n z = source m n z (steps body_{k}) ∧ machine code_{name} m n z ≠ invalid",
                    "intro m n z; cases m <;> cases n <;> cases z <;> decide +kernel",
                )
            else:
                theorem(
                    "same_" + name,
                    f"∀ x : Fin 256, pairMachine x.val code_{name} = pairSource x.val body_{k}",
                )
    for k, flags in [
        ("reverse", "true true true"),
        ("lazy", "false true true"),
        ("changed", "false true false"),
    ]:
        theorem("different_" + k, f"machine code_{k}_3 {flags} ≠ source {flags} (steps body_first)")
    theorem("different_fields", "pairMachine 1 code_swapped_s ≠ pairSource 1 body_digits")
    theorem("wrong_mask", "pairMachine 8 (code_digits_3.set 3 7) ≠ pairSource 8 body_digits")
    theorem(
        "wrong_error",
        "machine (code_first_3.set 55 1) true true true = division ∧ division ≠ source true true true (steps body_first)",
    )
    return "\n".join(lines) + "\n"
