"""Small instruction optimizer and checked register machine."""
from typing import Literal

Instruction = tuple[Literal["add", "emit"], int]
Program = tuple[Instruction, ...]
Trace = tuple[tuple[int, int], ...]
Observation = tuple[Literal["Ok", "Overflow"], int | None, Trace]


def run(program: Program, initial: int) -> Observation:
    value = initial
    events = []
    for op, arg in program:
        if op == "emit":
            events.append((arg, value))
        else:
            value += arg
            if value < -128 or value > 127:
                return "Overflow", None, tuple(events)
    return "Ok", value, tuple(events)


def lower(program: Program) -> Program:
    result: list[Instruction] = []
    for op, arg in program:
        if op == "emit":
            result.append((op, arg))
            continue
        if result and result[-1][0] == "add":
            combined = result[-1][1] + arg
            if -128 <= combined <= 127:
                result.pop()
                arg = combined
        if arg != 0:
            result.append(("add", arg))
    return tuple(result)
