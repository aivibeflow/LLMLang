"""Conventional DPLL for the two named variables of this research fixture."""

from dataclasses import dataclass
from enum import Enum
from typing import NamedTuple


class Variable(Enum):
    P = 1
    Q = 2


class Literal(NamedTuple):
    variable: Variable
    positive: bool


Clause = tuple[Literal, ...]
Cnf = tuple[Clause, ...]
Model = tuple[bool, bool]


class Disposition(Enum):
    SAT = "sat"
    UNSAT = "unsat"
    EXHAUSTED = "exhausted"


@dataclass(frozen=True)
class Run:
    disposition: Disposition
    model: Model | None
    visits: int


def decide(clauses: Cnf, limit: int | None = None) -> Run:
    """Decide the fixed research profile or report exhausted work."""
    visits = 0

    def search(residue: Cnf, bound: dict[Variable, bool]):
        nonlocal visits
        if limit is not None and visits == limit:
            return Disposition.EXHAUSTED, None
        visits += 1
        if () in residue:
            return Disposition.UNSAT, None
        if not residue:
            model = (bound.get(Variable.P, False), bound.get(Variable.Q, False))
            return Disposition.SAT, model

        unit = next((clause[0] for clause in residue if len(clause) == 1), None)
        if unit is not None:
            choices = (unit,)
        else:
            variable = next(variable for variable in Variable if variable not in bound)
            choices = (Literal(variable, False), Literal(variable, True))

        for literal in choices:
            assert literal.variable not in bound
            opposite = Literal(literal.variable, not literal.positive)
            restricted = tuple(tuple(item for item in clause if item != opposite)
                               for clause in residue if literal not in clause)
            disposition, model = search(restricted, bound | {literal.variable: literal.positive})
            if disposition is not Disposition.UNSAT:
                return disposition, model
        return Disposition.UNSAT, None

    assert limit is None or limit >= 0
    disposition, model = search(clauses, {})
    return Run(disposition, model, visits)
