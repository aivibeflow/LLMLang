"""Check public cluster identities and exact sign-test sensitivity under design assumptions."""

from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
from math import comb
from pathlib import Path
import platform
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "2d69557ca52aed2e120b392f92a55be1009e6829"
ROSTER = "research/language-design/RT-01/PUBLIC-CALIBRATION-ROSTER-01/evidence.json"
PROTOCOL = "agent-test-tasks/PROTOCOL.md"
CONTRACT_ONLY = "agent-test-tasks/CONTRACT-ONLY.md"
VARIANTS = "agent-test-tasks/VARIANTS.md"
PUBLIC = "public-development"
ALPHA = Fraction(1, 20)
TARGET = Fraction(4, 5)
MAXIMUM = 400


def sha(data):
    """Name a frozen input by its actual bytes."""
    return sha256(data).hexdigest()


def require(condition, reason):
    """Reject contradictions before publishing a result."""
    if not condition:
        raise ValueError(reason)


def pinned(path):
    """Read one locally unchanged public input at the recorded revision."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    require(data == (ROOT / path).read_bytes(), f"changed source: {path}")
    return data


def role_rows(assignments):
    """Check each public role brief and project against the roster."""
    rows = []
    for number in range(56, 70):
        task = f"T{number:02}"
        item = assignments[task]
        require(sha(pinned(item["brief"])) == item["brief_sha256"], "brief changed")
        require(sha(pinned(item["frozen_starter"])) == item["frozen_starter_sha256"], "project changed")
        rows.append({"task": task, "role": "author" if number % 2 == 0 else "audit",
                     "split": PUBLIC, "project_path": item["frozen_starter"],
                     "project_sha256": item["frozen_starter_sha256"],
                     "brief_sha256": item["brief_sha256"]})
    return rows


def project_clusters(rows):
    """Cluster both roles by exact project identity without merging role endpoints."""
    groups = {}
    expected_tasks = {f"T{i}" for i in range(56, 70)}
    require({r["task"] for r in rows} == expected_tasks and len(rows) == len(expected_tasks),
            "incomplete or duplicate role roster")
    for row in rows:
        groups.setdefault(row["project_sha256"], []).append(row)
    require(len(groups) == 7, "wrong distinct-project count")
    for pair in groups.values():
        roles = {row["role"]: row for row in pair}
        require(len(pair) == 2 and set(roles) == {"author", "audit"}, "wrong role pair")
        require(pair[0]["project_path"] == pair[1]["project_path"], "aliased project path")
        require({row["split"] for row in pair} == {PUBLIC}, "split crossed public project")
        expected_audit = "T" + str(int(roles["author"]["task"][1:]) + 1)
        require(roles["audit"]["task"] == expected_audit, "wrong paired task identity")
    return groups


def two_sided(wins, losses):
    """Return the conditional exact sign-test tail under fair independent signs."""
    n = wins + losses
    if not n:
        return None
    tail = sum(comb(n, i) for i in range(min(wins, losses) + 1))
    return min(Fraction(1), Fraction(2 * tail, 2**n))


def critical_wins(non_ties):
    """Find the smallest majority with an exact two-sided p-value at most alpha."""
    for wins in range(non_ties // 2 + 1, non_ties + 1):
        if two_sided(wins, non_ties - wins) <= ALPHA:
            return wins
    return None


def power_numerators(probability, thresholds):
    """Compute rejection mass numerators conditional on each non-tie count."""
    a, b = probability.as_integer_ratio()
    values = []
    for n, limit in enumerate(thresholds):
        if limit is None:
            values.append(0)
            continue
        values.append(sum(comb(n, k) * a**k * (b - a)**(n - k) for k in range(n + 1)
                          if k >= limit or k <= n - limit))
    return values


def power(n, probability, tie, masses):
    """Average conditional rejection probability over the count of non-ties."""
    b = probability.denominator
    if not tie:
        return Fraction(masses[n], b**n)
    tie_numerator, tie_denominator = tie.as_integer_ratio()
    non_tie_numerator = tie_denominator - tie_numerator
    numerator = sum(comb(n, d) * non_tie_numerator**d * tie_numerator**(n - d) *
                    masses[d] * b**(n - d) for d in range(n + 1))
    return Fraction(numerator, (tie_denominator * b)**n)


def exhaustive_power(n, probability, tie):
    """Independently enumerate outcome sequences for the small public examples."""
    weights = {-1: (1 - probability) * (1 - tie), 0: tie, 1: probability * (1 - tie)}
    mass = Fraction()
    for outcome in product(weights, repeat=n):
        wins = outcome.count(1)
        losses = outcome.count(-1)
        size = wins + losses
        difference = abs(wins - losses)
        if not size:
            continue
        extremes = sum(abs(signs.count(1) - signs.count(-1)) >= difference
                       for signs in product((-1, 1), repeat=size))
        if Fraction(extremes, 2**size) <= ALPHA:
            weight = Fraction(1)
            for sign in outcome:
                weight *= weights[sign]
            mass += weight
    return mass


def stored(value):
    """Retain exact probabilities and readable decimal forms together."""
    return {"fraction": str(value), "decimal": round(float(value), 8)}


def threshold_rows():
    """Record discrete signs needed across representative assigned cluster counts."""
    rows = {}
    for n in (4, 5, 6, 7, 8, 9, 10, 14, 20):
        limit = critical_wins(n)
        rows[n] = {"minimum_two_sided_p": stored(two_sided(n, 0)),
                   "minimum_one_sided_p": stored(Fraction(1, 2**n)),
                   "critical_two_sided_majority": limit}
    return rows


def sensitivity():
    """Compute benchmark power assumptions and verify selected values exhaustively."""
    thresholds = [critical_wins(n) for n in range(MAXIMUM + 1)]
    rows = []
    for probability in (Fraction(3, 5), Fraction(7, 10), Fraction(4, 5), Fraction(9, 10)):
        masses = power_numerators(probability, thresholds)
        for tie in (Fraction(0), Fraction(1, 4)):
            values = [power(n, probability, tie, masses) for n in range(MAXIMUM + 1)]
            for n in (4, 7):
                require(values[n] == exhaustive_power(n, probability, tie),
                        "conditional power disagrees with exhaustive outcome calculation")
            first = next((n for n, value in enumerate(values) if value >= TARGET), None)
            require(first is not None, "configured sweep too short")
            rows.append({"conditional_win_probability": str(probability), "tie_probability": str(tie),
                         "power_at_4": stored(values[4]), "power_at_7": stored(values[7]),
                         "first_count_at_target": first, "power_at_first_count": stored(values[first]),
                         "power_at_previous_count": stored(values[first - 1])})
    return rows


def negative_controls(rows):
    """Reject false roster clusters and illustrate how duplicated signs mislead."""
    faults = {
        "missing_audit": (rows[:-1], "incomplete or duplicate role roster"),
        "duplicated_role": ([*rows, rows[0]], "incomplete or duplicate role roster"),
        "split_crosses_project": ([rows[0] | {"split": "confirmation"}, *rows[1:]],
                                  "split crossed public project"),
        "role_claims_new_project": ([rows[0] | {"project_sha256": "0" * 64}, *rows[1:]],
                                    "wrong distinct-project count"),
    }
    refused = {}
    for name, (changed, reason) in faults.items():
        try:
            project_clusters(changed)
        except ValueError as exc:
            require(str(exc) == reason, f"wrong refusal for {name}")
            refused[name] = reason
        else:
            raise ValueError(f"admitted incompatible roster: {name}")
    return {
        "refused_rosters": refused,
        "no_discordant_clusters": two_sided(0, 0),
        "one_tied_project_6_wins": stored(two_sided(6, 0)),
        "two_tied_projects_5_wins": stored(two_sided(5, 0)),
        "duplicate_each_role_sign": {"distinct_6_wins_1_loss": stored(two_sided(6, 1)),
                                     "incorrect_12_wins_2_losses": stored(two_sided(12, 2))},
        "duplicate_each_pilot_sign_five_times": {"distinct_4_wins": stored(two_sided(4, 0)),
                                                  "incorrect_20_wins": stored(two_sided(20, 0))},
    }


def main():
    """Publish public cluster pins and design-only mathematical consequences."""
    blobs = {path: pinned(path) for path in (PROTOCOL, CONTRACT_ONLY, VARIANTS, ROSTER)}
    assignments = json.loads(blobs[ROSTER])["assignments"]
    rows = role_rows(assignments)
    clusters = project_clusters(rows)
    pilot = {}
    for task in ("T01", "T02", "T03", "T04"):
        entry = assignments[task]
        require(sha(pinned(entry["brief"])) == entry["brief_sha256"], "pilot brief changed")
        pilot[task] = {"brief_path": entry["brief"], "brief_sha256": entry["brief_sha256"]}
    receipt = {
        "pin": PIN, "sources_sha256": {path: sha(blob) for path, blob in blobs.items()},
        "checker_sha256": sha(Path(__file__).read_bytes()), "python": platform.python_version(),
        "public_project_clusters": clusters, "public_pilot_tasks": pilot,
        "pilot_proposed_paired_runs_per_task": 5, "pilot_proposed_maximum_runs": 40,
        "assumptions": {"alpha_two_sided": str(ALPHA), "target_power": str(TARGET),
                        "maximum_nominal_count_searched": MAXIMUM, "cluster_signs": "independent",
                        "tie_conditioning": "discard observed ties before computing the discrete p value"},
        "thresholds": threshold_rows(), "hypothetical_sensitivity": sensitivity(),
        "controls": negative_controls(rows), "live_outcomes": 0,
    }
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
