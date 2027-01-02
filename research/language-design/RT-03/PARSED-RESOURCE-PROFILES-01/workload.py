def request(job: Role, hops: Int) -> Settlement:
    if is_cancelled(job):
        return cleanup(job, "cancelled", hops)
    if not has_grant(job):
        return cleanup(job, "denied", hops)
    if not can_update(job):
        return cleanup(job, "underflow", hops)
    return cleanup(job, update(job), hops)


def cleanup(job: Role, outcome: Outcome, hops: Int) -> Settlement:
    if hops == 0:
        return settle(job, outcome)
    return cleanup(job, outcome, hops - 1)


def cancel(job: Role) -> Bool:
    return request_cancel(job)
