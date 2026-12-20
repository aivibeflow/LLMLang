def service(flag: bool, depth: int):
    if flag:
        emit("write", 7)
    if depth:
        service(flag, depth - 1)
    if not flag:
        stop()


def task(flag: bool, depth: int):
    emit("acquire", 1)
    try:
        with handle("write"):
            service(flag, depth)
    finally:
        emit("release", 1)
