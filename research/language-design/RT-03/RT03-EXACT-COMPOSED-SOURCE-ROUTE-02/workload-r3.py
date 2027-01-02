"""Benign composed reference workload; token ownership is an explicit fixture."""
import asyncio
import sys

FUEL = 3


class ForcedUnwind(Exception):
    pass


def mark(event):
    print(event, flush=True)


def acquire(name, holder):
    mark(f"{name}:acquire:{holder}")
    return {"name": name, "holder": holder, "live": True}


def move(token, old, new):
    assert token["live"] and token["holder"] == old
    token["holder"] = new
    mark(f"{token['name']}:move:{old}>{new}")
    return token


def release(token, holder, diverge=False):
    assert token["live"] and token["holder"] == holder
    mark(f"{token['name']}:release:begin:{holder}")
    if diverge:
        while True:
            pass
    token["live"] = False
    mark(f"{token['name']}:release:end:{holder}")


def inner_return(token):
    move(token, "relay", "inner")
    return move(token, "inner", "relay")


def return_owner(token):
    move(token, "caller", "relay")
    incoming = inner_return(token)
    give_back = move(incoming, "relay", "caller")
    mark(f"{give_back['name']}:returned")
    return give_back


async def parked_owner(token, ready):
    move(token, "caller", "worker")
    try:
        mark("cancel:parked")
        ready.set()
        await asyncio.Event().wait()
        raise AssertionError("the park used only for cancellation")
    finally:
        mark("cancel:finally")
        release(token, "worker")


async def cancellation():
    token = return_owner(acquire("C", "caller"))
    ready = asyncio.Event()
    job = asyncio.create_task(parked_owner(token, ready))
    await ready.wait()
    mark("cancel:request")
    assert job.cancel()
    try:
        await job
    except asyncio.CancelledError:
        mark("cancel:observed")
        assert job.cancelled()
    else:
        raise AssertionError("cancellation was not observed")
    assert not token["live"]


def work():
    token = return_owner(acquire("W", "caller"))
    pending = 3
    fuel = FUEL
    consumed = 0
    try:
        while pending and fuel:
            pending -= 1
            fuel -= 1
            consumed += 1
            mark(f"work:step:{consumed}")
        if pending:
            mark(f"work:authored-incomplete:{pending}")
        else:
            mark("work:complete")
    finally:
        release(token, "caller")


def raise_from_inner(owner):
    move(owner, "outer", "thrower")
    try:
        mark("unwind:raise")
        raise ForcedUnwind("deterministic benign control")
    finally:
        release(owner, "thrower")


def unwind(owner):
    move(owner, "caller", "outer")
    witness = acquire("V", "outer")
    try:
        raise_from_inner(owner)
    finally:
        release(witness, "outer")


async def entrypoint(diverge):
    await cancellation()
    work()
    owner = acquire("U", "caller")
    try:
        unwind(owner)
    except ForcedUnwind:
        assert not owner["live"]
        mark("unwind:caught")
    else:
        raise AssertionError("expected a cross-call unwind")
    tail = return_owner(acquire("D", "caller"))
    try:
        mark("tail:ready")
    finally:
        release(tail, "caller", diverge=diverge)
    mark("entry:complete")


if __name__ == "__main__":
    mode, = sys.argv[1:]
    assert mode in ("finite", "diverge")
    asyncio.run(entrypoint(mode == "diverge"))
