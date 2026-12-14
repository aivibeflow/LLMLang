"""A workspace client, a validation receipt and one publication boundary."""
from typing import NamedTuple


class Pin(NamedTuple):
    version: str
    snapshot: str


class Edit(NamedTuple):
    revision: int
    candidate: str


class Server(NamedTuple):
    history: tuple[str, ...]
    provider: Pin
    edits: tuple[Edit, Edit]


class Receipt(NamedTuple):
    workspace: int
    base: str
    edit: Edit
    provider: Pin
    verdict: str


def commit(server: Server, workspace: int, base: str,
           receipt: Receipt | None) -> tuple[str, Server]:
    edit = server.edits[workspace]
    if base != server.history[-1]:
        return "Conflict", server
    if receipt is None or receipt.verdict != "Pass":
        return "Unverified", server
    if (receipt.workspace != workspace or receipt.base != base
            or receipt.edit != edit
            or receipt.provider.version != server.provider.version):
        return "Stale", server
    return "Published", server._replace(history=server.history + (edit.candidate,))
