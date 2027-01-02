"""Bounded model of a fixed-extent exclusive loan at one returning ABI call."""

from ctypes import alignment, c_long, c_uint8, c_uint16, c_uint32, c_uint64, sizeof
from dataclasses import dataclass, replace
from itertools import product
import json
import platform
import sys


TARGET = "linux-x86_64-lp64"
MAX_OBJECT_BYTES = (1 << 63) - 1
WORD_LAYOUT = {"U8": (1, 1), "U16": (2, 2), "U32": (4, 4), "U64": (8, 8)}
C_WORD = {"U8": c_uint8, "U16": c_uint16, "U32": c_uint32, "U64": c_uint64}


@dataclass(frozen=True)
class Scope:
    """Exact identities and the positional occurrence supplied by the caller graph."""

    caller: str
    body: str
    caller_contract: str
    call_site: int
    argument: int
    provider: str
    provider_contract: str
    raw_provider: str
    target: str


@dataclass(frozen=True)
class Allocation:
    """Typed facts at the boundary of the model, including lifetime and origin."""

    origin: int
    element: str
    length: int
    live: bool = True
    fresh_local: bool = True
    mutable: bool = True
    initialized: bool = True
    escaped: bool = False


@dataclass(frozen=True)
class Query:
    """One exact operand and the requested writable extent at that operand."""

    scope: Scope
    allocation: Allocation
    operand_origin: int
    byte_offset: int
    exclusive: bool
    # Known IDs mean distinct, live local allocation origins. None is unresolved.
    live_loan_origins: tuple[int | None, ...]
    required_bytes: int
    required_alignment: int


@dataclass(frozen=True)
class Evidence:
    """A checked capacity and alignment claim tied to the complete query."""

    query: Query
    capacity: int
    alignment: int


def construct(query: Query) -> Evidence | None:
    """Check a full reborrow of a local unsigned-integer array."""
    scope, array = query.scope, query.allocation
    identities = (scope.caller, scope.body, scope.caller_contract, scope.provider,
                  scope.provider_contract, scope.raw_provider)
    if scope.target != TARGET or scope.call_site < 0 or not 0 <= scope.argument < 6:
        return None
    if any(len(identity) != 64 or any(c not in "0123456789abcdef" for c in identity)
           for identity in identities):
        return None
    if not (array.live and array.fresh_local and array.mutable and array.initialized):
        return None
    if array.escaped or not query.exclusive or query.byte_offset != 0:
        return None
    if query.operand_origin != array.origin or array.origin < 0:
        return None
    if any(origin is None or origin < 0 or origin == array.origin
           for origin in query.live_loan_origins):
        return None
    layout = WORD_LAYOUT.get(array.element)
    if layout is None or array.length <= 0:
        return None
    stride, align = layout
    capacity = stride * array.length
    required_align = query.required_alignment
    if not 0 < query.required_bytes <= capacity <= MAX_OBJECT_BYTES:
        return None
    if required_align <= 0 or required_align & (required_align - 1) or align % required_align:
        return None
    return Evidence(query, capacity, align)


def replay(query: Query, evidence: Evidence) -> bool:
    """Reject evidence unless it equals the result for this reconstructed query."""
    return construct(query) == evidence


def byte_oracle(element: str, length: int, required: int, align: int) -> bool:
    """Compare host C-array coverage over all naturally aligned address residues."""
    layout = C_WORD[element] * length
    for base in range(0, max(alignment(layout), align), alignment(layout)):
        storage = set(range(base, base + sizeof(layout)))
        if base % align != 0 or not set(range(base, base + required)).issubset(storage):
            return False
    return required != 0


def experiment() -> dict:
    """Run the independent byte oracle and exact occurrence/loan mutations."""
    if (sys.platform, platform.machine(), sys.byteorder, sizeof(c_long)) != (
        "linux", "x86_64", "little", 8
    ):
        raise RuntimeError("the independent C-array oracle requires Linux x86-64 LP64")

    # Synthetic identities avoid implying that this model resolves a published call.
    scope = Scope("a" * 64, "b" * 64, "c" * 64, 0, 1, "d" * 64, "e" * 64, "f" * 64, TARGET)
    base = Query(scope, Allocation(0, "U64", 18), 0, 0, True, (), 144, 8)
    original = construct(base)
    assert original is not None and (original.capacity, original.alignment) == (144, 8)
    assert replay(base, original)
    assert construct(replace(base, live_loan_origins=(1,))) is not None

    rejected_queries = {
        "short_storage": replace(base, allocation=replace(base.allocation, length=17)),
        "narrow_element": replace(base, allocation=replace(base.allocation, element="U32")),
        "non_integer_element": replace(base, allocation=replace(base.allocation, element="Bool")),
        "shared_operand": replace(base, exclusive=False),
        "changed_origin": replace(base, operand_origin=1),
        "past_base": replace(base, byte_offset=8),
        "same_origin_live_loan": replace(base, live_loan_origins=(0,)),
        "unknown_live_loan_origin": replace(base, live_loan_origins=(None,)),
        "dead": replace(base, allocation=replace(base.allocation, live=False)),
        "not_fresh": replace(base, allocation=replace(base.allocation, fresh_local=False)),
        "immutable": replace(base, allocation=replace(base.allocation, mutable=False)),
        "uninitialized": replace(base, allocation=replace(base.allocation, initialized=False)),
        "escaped": replace(base, allocation=replace(base.allocation, escaped=True)),
        "stronger_alignment": replace(base, required_alignment=16),
        "malformed_alignment": replace(base, required_alignment=3),
        "capacity_overflow": replace(base, allocation=replace(base.allocation, length=1 << 60)),
        "wrong_abi": replace(base, scope=replace(scope, target="other")),
        "invalid_word_position": replace(base, scope=replace(scope, argument=6)),
        "bad_identity": replace(base, scope=replace(scope, raw_provider="z" * 64)),
    }
    for name, query in rejected_queries.items():
        assert construct(query) is None, name

    valid_scope_changes = {
        "moved_caller": replace(scope, caller="1" * 64),
        "changed_body": replace(scope, body="2" * 64),
        "changed_call_site": replace(scope, call_site=1),
        "changed_argument": replace(scope, argument=2),
        "changed_wrapper": replace(scope, provider="3" * 64),
        "changed_caller_contract": replace(scope, caller_contract="4" * 64),
        "changed_provider_contract": replace(scope, provider_contract="5" * 64),
        "changed_raw_provider": replace(scope, raw_provider="6" * 64),
    }
    for name, changed in valid_scope_changes.items():
        query = replace(base, scope=changed)
        assert construct(query) is not None and not replay(query, original), name
    assert not replay(base, replace(original, alignment=16))
    assert not replay(base, replace(original, capacity=145))
    assert not replay(replace(base, required_bytes=143), original)
    assert not replay(replace(base, required_alignment=4), original)

    lengths = (0, 1, 2, 3, 4, 18)
    extents = (0, 1, 2, 3, 4, 7, 8, 9, 15, 16, 17, 24, 31, 32, 33, 63, 64, 65, 143, 144, 145)
    alignments = (1, 2, 4, 8, 16)
    outcomes = {}
    for element in WORD_LAYOUT:
        bits = []
        for length, required, align in product(lengths, extents, alignments):
            query = replace(base, allocation=Allocation(0, element, length),
                            required_bytes=required, required_alignment=align)
            observed = construct(query) is not None
            expected = byte_oracle(element, length, required, align)
            assert observed == expected, (query, observed, expected)
            bits.append("1" if observed else "0")
        outcomes[element] = {"accepted": bits.count("1"), "cases": len(bits), "bits": "".join(bits)}
    return {
        "format": 1,
        "dimensions": {"length_elements": lengths, "required_bytes": extents,
                       "required_alignment_bytes": alignments},
        "outcomes": outcomes,
        "stat_geometry_example": {"capacity_bytes": original.capacity, "alignment_bytes": original.alignment},
        "query_rejections": sorted(rejected_queries),
        "stale_evidence_rejections": sorted([
            *valid_scope_changes, "reported_alignment", "reported_capacity",
            "required_extent", "required_alignment",
        ]),
    }


if __name__ == "__main__":
    print(json.dumps(experiment(), indent=2, sort_keys=True))
