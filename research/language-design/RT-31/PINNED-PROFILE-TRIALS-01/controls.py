"""Verify finite choice equivalence and seeded attribution without inference."""
import json
from pathlib import Path
import tempfile

from run import DATA, UNSUPPORTED, canonical, grade, load_code, prompt_options


def main():
    verdicts = {}
    with tempfile.TemporaryDirectory(prefix="rt31-profile-controls-") as scratch:
        _, backend = load_code(Path(scratch))
        for task in DATA["tasks"]:
            graphs = []
            dispositions = []
            for profile in DATA["profiles"]:
                _, forms = prompt_options(profile, backend, task)
                encoded = [backend["encode"](canonical(backend, backend["parse"](profile, source)))
                           for source in forms if source != UNSUPPORTED]
                graphs.append(encoded)
                dispositions.append([grade(profile, backend, task, form) for form in forms])
                if task["target"] is not None:
                    assert grade(profile, backend, task, forms[task["target"]] + ")") == "syntax-error"
            assert graphs[0] == graphs[1] == graphs[2]
            assert dispositions[0] == dispositions[1] == dispositions[2]
            if task["target"] is None:
                assert dispositions[0][-1] == "unsupported"
            else:
                assert dispositions[0].count("accepted") == 1 and dispositions[0][task["target"]] == "accepted"
            if task["family"] == "trace":
                assert dispositions[0][0] == "trace-error"
            verdicts[task["id"]] = {"exact_equal_option_graphs": len(graphs[0]), "ordered_dispositions": dispositions[0]}
    return verdicts


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
