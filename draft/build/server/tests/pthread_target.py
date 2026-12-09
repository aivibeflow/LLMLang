"""Exercise the hosted POSIX thread adapters through the same ELF as LLMLang threads."""

import json
import os
from pathlib import Path
import subprocess

from c_import_target import binding, declaration, file_digest, make_archive
from mcp_e2e import apply_request, local, scope, server
from pthread_packages import declarations
from run_timing import step
from libc_fixtures import ERRNO, PTHREAD_CREATE, PTHREAD_JOIN, export, publish_package


def run_posix_cancellation_control(root, output, optimize):
    source = Path(__file__).with_name("fixtures") / "posix_cancel_io.c"
    level = "O3" if optimize else "O0"
    binary = root / f"posix_cancel_io_{level}"
    library = Path(output["artifact"])
    with step("compiler", f"cc-posix-cancel-io-{level}"):
        subprocess.run([
            "cc", "-std=c17", "-D_POSIX_C_SOURCE=200809L", "-Wall", "-Wextra", "-Werror",
            f"-{level}", "-pthread", "-include", output["header"],
            source, library, "-o", binary,
        ], check=True, timeout=30)
    with step("command", f"run-posix-cancel-io-{level}"):
        subprocess.run([binary], check=True, timeout=10)


def check_pthread_policies(executable, root):
    policies = ("create_status", "publish_output", "join_claim_denial")
    interfaces = []
    for policy in policies:
        interface = f"{policy}_interface"
        interfaces.extend((
            {"op": "put_interface", "id": interface, "name": policy,
             "public_contract": local(f"{policy}_contract")},
            {"op": "bind", "interface": local(interface), "implementation": local(policy),
             "expected_implementation": None},
        ))
    candidates = (
        ("pthread-scalar-policies", declarations(), None),
        ("invalid-start", declarations(validation="{ total_scalar({ return 22i32; }) }"), "create_status"),
        ("publish-on-failure", declarations(publication="{ total_scalar({ return output_present; }) }"),
         "publish_output"),
        ("wrong-join-denial", declarations(denial="{ total_scalar({ return 3i32; }) }"), "join_claim_denial"),
    )
    # The policy probes share the suite catalog: the scalar-policies
    # publication has a suite-unique name, and the three negative probes
    # refuse their commits by design, so nothing is published for them.
    with server(executable, root) as client:
        for name, rules, mutant in candidates:
            workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
            candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
                {"op": "set_version", "version": "1", "expected_version": None},
                *rules,
                *interfaces,
            ]))
            if mutant is None:
                checked = client.call("verify_workspace", scope(candidate))
                report = checked["report"]["report"]
                assert report["status"] == "VERIFIED", report
                assert {report["identities"][row["function"]]["implementation_hash"]
                        for row in report["checks"] if row["body"] == "verified"} == {
                    candidate["identities"][policy] for policy in policies
                }, report
                published = client.call("commit_workspace", scope(candidate))
                assert published["version"] == "1", published
                continue
            rejected = client.call("commit_workspace", scope(candidate), succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
            verification = rejected["verification"]
            assert verification["report"]["report"]["status"] == "REJECTED", verification
            assert {row["function"]["impl_hash"] for row in verification["failures"]
                    if row["kind"] == "body-postcondition" and row["evidence"]["status"] == "confirmed-source"} == {
                candidate["identities"][mutant]
            }, verification


def check_affine_join_claim(client, builtin):
    for name, usage, error, dependencies in (
        ("claim_probe", """
    let _first = thread::wait_claimed(claim);
    let _second = thread::wait_claimed(claim);
""", "E0382", {}),
        ("claim_thread_probe", """
    let _worker = builtin::thread_spawn_i64(move || {
        let _result = thread::wait_claimed(claim);
        0i64
    });
""", "E0277", {"builtin": builtin}),
    ):
        package = publish_package(client.call, name, dependencies, export(
            f"{name}.invalid_claim", "(id: U64) -> I32", """{
    let claim = match unsafe { thread::claim_registered(id) } {
        Ok(value) => value, Err(_) => return 1,
    };
""" + usage + """
    0
}""",
        ))
        rejected = client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and error in rejected["message"], rejected


def check_affine_thread_registration(client):
    package = publish_package(client.call, "start_probe", {}, export(
        "start_probe.invalid_registration", PTHREAD_CREATE, """{
    let callback = match entry { Some(value) => value, None => return 1 };
    let started = match unsafe { thread::start_unregistered(callback, context) } {
        Ok(value) => value, Err(_) => return 1,
    };
    let _first = thread::register_started(started);
    let _second = thread::register_started(started);
    0
}""",
    ))
    rejected = client.call("build_package", {
        "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=False)
    assert rejected["code"] == "BuildFailed" and "E0382" in rejected["message"], rejected


def check_pthreads(executable, root, packages):
    for provider in ("builtin", "catalog_builtin"):
        interfaces = json.loads((Path(packages[provider]["package_path"]) / "interfaces.json").read_text())
        assert all(row["name"] not in {"builtin.thread_pthread_create", "builtin.thread_pthread_join"}
                   for row in interfaces)
    libc_functions = json.loads((Path(packages["libc"]["package_path"]) / "functions.json").read_text())
    assert all("builtin::thread_pthread_" not in row["canonicalBody"] for row in libc_functions)
    check_pthread_policies(executable, root)
    with step("compiler", "cc-source-pthread-worker"):
        worker = make_archive(root, "source_pthread_worker", """
#include <stdint.h>

extern int *__llmlang_context_v1_errno_location(void);
typedef void *(*Entry)(void *);

static void *entry(void *context)
{
    int *slot = __llmlang_context_v1_errno_location();
    int32_t *value = context;
    if (*slot != 0 || *value != 21)
        return 0;
    *slot = 57;
    *value *= 2;
    return __llmlang_context_v1_errno_location() == slot && *slot == 57 ? context : 0;
}

Entry source_pthread_entry(int unused)
{
    (void)unused;
    return entry;
}
""")
    with server(executable, root / "libc-pthread-author") as client:
        for snapshot in packages.values():
            loaded = client.call("import_package", {"path": snapshot["package_path"]})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        check_affine_join_claim(client, packages["builtin"])
        check_affine_thread_registration(client)
        snapshot = author_thread_probe(client, packages)
        program = author_pthread_program(client, packages["libc"], worker)
    with server(executable, root / "libc-pthread-fresh") as client:
        for package in (*packages.values(), snapshot, program):
            loaded = client.call("import_package", {"path": package["package_path"]})
            assert loaded["snapshot_id"] == package["snapshot_id"]
        for optimize in (False, True):
            level = "O3" if optimize else "O0"
            with step("scenario", f"POSIX pthread library build {level}"):
                output = client.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                    "artifact_kind": "c_shared", "optimize": optimize,
                })
            run_thread_probe(root, output, optimize)
            arguments = {
                "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                "native_archives": {file_digest(worker): str(worker)},
            }
            rejected = client.call("build_package", {
                **arguments, "runtime_profile": "independent",
            }, succeeds=False)
            assert rejected["code"] == "UnsupportedProfile", rejected
            assert "reachable hosted OS thread adapters" in rejected["message"], rejected
            hosted = client.call("build_package", arguments)
            assert hosted["runtime_provider"] == output["runtime_provider"], hosted
            with step("command", f"run-source-pthread-program-{level}"):
                subprocess.run([hosted["artifact"]], check=True, timeout=10)


def author_pthread_program(client, libc, worker):
    callback = declaration("worker", "source_pthread_entry", worker)
    callback["signature"] = "(unused: I32) -> CFunction<CMutPtr<Void>,CMutPtr<Void>>"
    callback["c_import"].pop("signature")
    return publish_package(client.call, "pthread_program", {"libc": libc}, [
        callback, *binding("worker", target=True),
        *export("main", "() -> ExitStatus", """{
            let parent = unsafe { libc::errno_location() };
            libc::errno_set(72i32);
            let mut input = 21i32;
            let address = &mut input as CMutPtr<I32> as CMutPtr<Void>;
            let mut token = 0u64;
            let mut result: CMutPtr<Void> = c_null_mut();
            unsafe {
                let entry = pthread_program::worker(0i32);
                if libc::pthread_create(&mut token as CMutPtr<U64>, c_null(), entry, address) != 0i32
                    || token == 0u64 || libc::errno_get() != 72i32 { return 1; }
                if libc::pthread_join(token, &mut result as CMutPtr<CMutPtr<Void>>) != 0i32
                    || result != address || input != 42i32 { return 2; }
                if libc::errno_location() != parent || *parent != 72i32 { return 3; }
            }
            0
        }"""),
    ])


def author_thread_probe(client, packages):
    source = """{
        let parent = unsafe { libc::errno_location() as U64 };
        let worker = builtin::thread_spawn_i64(move || {
            unsafe {
                let slot = libc::errno_location();
                if slot as U64 == parent || *slot != 0i32 { return -1i64; }
                *slot = 57i32;
                if libc::errno_location() != slot { return -2i64; }
                *slot as I64
            }
        });
        match worker {
            Ok(handle) => match builtin::thread_join_i64(handle) {
                Ok(result) => result,
                Err(_) => -3i64,
            },
            Err(_) => -4i64,
        }
    }"""
    return publish_package(client.call, "pthread_probe", {
        "builtin": packages["builtin"], "libc": packages["libc"],
    }, [
        *export("errno_location", ERRNO, "{ unsafe { libc::errno_location() } }", c_symbol="llmlang_c_errno_location",
                c_signature={"parameters": [], "result": "int_ptr"}),
        *export("pthread_create", PTHREAD_CREATE,
                "{ unsafe { libc::pthread_create(handle, attributes, entry, context) } }",
                c_symbol="llmlang_c_pthread_create", c_signature={"parameters": [None] * 4, "result": "int"}),
        *export("pthread_join", PTHREAD_JOIN, "{ unsafe { libc::pthread_join(handle, result) } }",
                c_symbol="llmlang_c_pthread_join", c_signature={"parameters": [None] * 2, "result": "int"}),
        *export("language_thread", "() -> I64", source, c_symbol="llmlang_c_language_thread"),
    ])


def run_thread_probe(root, output, optimize):
    header = Path(output["header"])
    library = Path(output["artifact"])
    source = root / "pthread_consumer.c"
    source.write_text(f"""
#define _POSIX_C_SOURCE 200809L
#include "{header.name}"
#include <assert.h>
#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdlib.h>

typedef void *(*Entry)(void *);
typedef int (*Create)(uint64_t *, const void *, Entry, void *);
typedef int (*Join)(uint64_t, void **);
static Create start = llmlang_c_pthread_create;
static Join join = llmlang_c_pthread_join;

static pthread_key_t cleanup_key;
static _Atomic unsigned cleaned;

struct State {{
    pthread_mutex_t lock;
    pthread_cond_t change;
    uint64_t token;
    unsigned waits;
    bool proceed;
    bool check_live_join;
    bool checked;
    uintptr_t slot;
    int input;
    int output;
}};

static int probe_failed_join(struct State *state) {{
    void *result = &state->input;
    int status = join(state->token, &result);
    assert(result == &state->input);
    assert(LLMLANG_ERRNO == 19);
    return status;
}}

static void cleanup(void *value) {{
    struct State *state = value;
    assert(state);
    assert(LLMLANG_ERRNO == 19);
    if (state->check_live_join)
        assert(probe_failed_join(state) == ESRCH);
    atomic_fetch_add_explicit(&cleaned, 1, memory_order_relaxed);
}}

static void *entry(void *ptr) {{
    struct State *state = ptr;
    assert(state->input == 21 && LLMLANG_ERRNO == 0);
    LLMLANG_ERRNO = 19;
    assert(pthread_setspecific(cleanup_key, ptr) == 0);
    assert(pthread_mutex_lock(&state->lock) == 0);
    state->slot = (uintptr_t)llmlang_c_errno_location();
    while (!state->proceed) {{
        ++state->waits;
        assert(pthread_cond_broadcast(&state->change) == 0);
        assert(pthread_cond_wait(&state->change, &state->lock) == 0);
    }}
    if (state->check_live_join) {{
        assert(probe_failed_join(state) == EDEADLK);
        state->checked = true;
        assert(pthread_cond_broadcast(&state->change) == 0);
    }}
    assert(pthread_mutex_unlock(&state->lock) == 0);
    if (state->check_live_join) {{
        /* Stay alive until the main thread claims the token and waits for us. */
        int status;
        while ((status = probe_failed_join(state)) == EDEADLK)
            assert(sched_yield() == 0);
        assert(status == ESRCH);
    }}
    state->output = state->input * 2;
    return &state->output;
}}

struct JoinAttempt {{
    struct State *state;
    uint64_t token;
    unsigned cleanups_before;
    int marker;
    int status;
    uintptr_t slot;
}};

static void *concurrent_join(void *arg) {{
    struct JoinAttempt *attempt = arg;
    struct State *state = attempt->state;
    attempt->slot = (uintptr_t)llmlang_c_errno_location();
    assert(LLMLANG_ERRNO == 0);
    LLMLANG_ERRNO = attempt->marker;
    errno = EDOM;
    void *result = &attempt->marker;
    attempt->status = join(attempt->token, &result);
    assert(LLMLANG_ERRNO == attempt->marker && errno == EDOM);
    if (attempt->status == ESRCH) {{
        assert(result == &attempt->marker);
        assert(atomic_load_explicit(&cleaned, memory_order_relaxed) == attempt->cleanups_before);
        assert(pthread_mutex_lock(&state->lock) == 0);
        state->proceed = true;
        assert(pthread_cond_broadcast(&state->change) == 0);
        assert(pthread_mutex_unlock(&state->lock) == 0);
    }} else {{
        assert(attempt->status == 0);
        assert(result == &state->output && *(int *)result == 42);
        assert(atomic_load_explicit(&cleaned, memory_order_relaxed) == attempt->cleanups_before + 1);
    }}
    return NULL;
}}

static void check_concurrent_joins(void) {{
    struct State state = {{
        .lock = PTHREAD_MUTEX_INITIALIZER, .change = PTHREAD_COND_INITIALIZER, .input = 21,
    }};
    unsigned cleanups_before = atomic_load_explicit(&cleaned, memory_order_relaxed);
    uint64_t token;
    assert(start(&token, NULL, entry, &state) == 0);
    assert(pthread_mutex_lock(&state.lock) == 0);
    while (state.waits == 0)
        assert(pthread_cond_wait(&state.change, &state.lock) == 0);
    assert(pthread_mutex_unlock(&state.lock) == 0);

    /* Only the contender that receives ESRCH can release the held worker. */
    struct JoinAttempt attempts[] = {{
        {{ .state = &state, .token = token, .cleanups_before = cleanups_before, .marker = 83 }},
        {{ .state = &state, .token = token, .cleanups_before = cleanups_before, .marker = 84 }},
    }};
    pthread_t contenders[2];
    for (unsigned index = 0; index < 2; ++index)
        assert(pthread_create(&contenders[index], NULL, concurrent_join, &attempts[index]) == 0);
    for (unsigned index = 0; index < 2; ++index)
        assert(pthread_join(contenders[index], NULL) == 0);
    assert((attempts[0].status == 0 && attempts[1].status == ESRCH) ||
           (attempts[1].status == 0 && attempts[0].status == ESRCH));
    assert(attempts[0].slot != attempts[1].slot);
    assert(attempts[0].slot != state.slot && attempts[1].slot != state.slot);
    assert(pthread_cond_destroy(&state.change) == 0);
    assert(pthread_mutex_destroy(&state.lock) == 0);
}}

struct DeferredJoin {{
    uint64_t token;
    void *result;
    pthread_barrier_t gate;
    unsigned target_cleanups_before;
    unsigned cleanups;
    bool joined;
}};

static void wait_join_gate(pthread_barrier_t *gate) {{
    int status = pthread_barrier_wait(gate);
    assert(status == 0 || status == PTHREAD_BARRIER_SERIAL_THREAD);
}}

static void record_joiner_cleanup(void *arg) {{
    struct DeferredJoin *attempt = arg;
    assert(attempt->joined && LLMLANG_ERRNO == 81);
    ++attempt->cleanups;
}}

static void *join_with_deferred_request(void *arg) {{
    struct DeferredJoin *attempt = arg;
    int previous_state;
    assert(pthread_setcanceltype(PTHREAD_CANCEL_DEFERRED, NULL) == 0);
    assert(pthread_setcancelstate(PTHREAD_CANCEL_DISABLE, &previous_state) == 0);
    assert(previous_state == PTHREAD_CANCEL_ENABLE);
    pthread_cleanup_push(record_joiner_cleanup, attempt);
    wait_join_gate(&attempt->gate);
    wait_join_gate(&attempt->gate);
    LLMLANG_ERRNO = 81;
    errno = EDOM;
    assert(join(attempt->token, &attempt->result) == 0);
    assert(LLMLANG_ERRNO == 81 && errno == EDOM);
    assert(atomic_load_explicit(&cleaned, memory_order_relaxed) ==
           attempt->target_cleanups_before + 1);
    attempt->joined = true;
    assert(pthread_setcancelstate(previous_state, NULL) == 0);
    pthread_testcancel();
    pthread_cleanup_pop(0);
    return attempt;
}}

static void check_deferred_join(bool queue_request) {{
    struct State state = {{
        .lock = PTHREAD_MUTEX_INITIALIZER, .change = PTHREAD_COND_INITIALIZER,
        .check_live_join = true, .input = 21,
    }};
    struct DeferredJoin attempt = {{
        .result = &state.input,
        .target_cleanups_before = atomic_load_explicit(&cleaned, memory_order_relaxed),
    }};
    assert(start(&attempt.token, NULL, entry, &state) == 0);
    assert(pthread_mutex_lock(&state.lock) == 0);
    state.token = attempt.token;
    state.proceed = true;
    assert(pthread_cond_broadcast(&state.change) == 0);
    while (!state.checked)
        assert(pthread_cond_wait(&state.change, &state.lock) == 0);
    assert(pthread_mutex_unlock(&state.lock) == 0);
    /* The worker checks self-join and waits for the joiner's claim before exiting. */
    assert(pthread_barrier_init(&attempt.gate, NULL, 2) == 0);
    pthread_t joiner;
    assert(pthread_create(&joiner, NULL, join_with_deferred_request, &attempt) == 0);
    wait_join_gate(&attempt.gate);
    if (queue_request)
        assert(pthread_cancel(joiner) == 0);
    wait_join_gate(&attempt.gate);
    void *status = NULL;
    assert(pthread_join(joiner, &status) == 0);
    assert(status == (queue_request ? PTHREAD_CANCELED : (void *)&attempt));
    assert(attempt.joined && attempt.cleanups == (queue_request ? 1u : 0u));
    assert(attempt.result == &state.output && state.output == 42);
    assert(join(attempt.token, &attempt.result) == ESRCH && attempt.result == &state.output);
    assert(LLMLANG_ERRNO == 72);
    assert(pthread_barrier_destroy(&attempt.gate) == 0);
    assert(pthread_cond_destroy(&state.change) == 0);
    assert(pthread_mutex_destroy(&state.lock) == 0);
}}

static void *unexpected_entry(void *arg) {{
    (void)arg;
    abort();
}}

int main(int argc, char **argv) {{
    (void)argv;
    LLMLANG_ERRNO = 72;
    uint64_t token = UINT64_MAX;
    if (argc > 1) {{
        errno = EDOM;
        assert(start(&token, NULL, unexpected_entry, NULL) == (argc > 2 ? EPERM : EAGAIN));
        assert(token == UINT64_MAX && LLMLANG_ERRNO == 72 && errno == EDOM);
        if (argc == 2)
            return 0;
    }}
    errno = EDOM;
    /* The C adapter must reject a null output before invoking the callback. */
    assert(start(NULL, NULL, unexpected_entry, NULL) == EINVAL);
    assert(start(&token, NULL, NULL, NULL) == EINVAL);
    assert(token == UINT64_MAX);
    pthread_attr_t unsupported;
    assert(pthread_attr_init(&unsupported) == 0);
    errno = EDOM;
    assert(start(&token, &unsupported, unexpected_entry, NULL) == ENOTSUP);
    assert(token == UINT64_MAX);
    assert(LLMLANG_ERRNO == 72 && errno == EDOM);
    assert(pthread_attr_destroy(&unsupported) == 0);
    assert(pthread_key_create(&cleanup_key, cleanup) == 0);
    struct State state = {{
        .lock = PTHREAD_MUTEX_INITIALIZER, .change = PTHREAD_COND_INITIALIZER,
        .check_live_join = true, .input = 21,
    }};
    assert(start(&token, NULL, entry, &state) == 0);
    assert(pthread_mutex_lock(&state.lock) == 0);
    while (state.waits < 1)
        assert(pthread_cond_wait(&state.change, &state.lock) == 0);
    assert(state.slot != (uintptr_t)llmlang_c_errno_location());
    assert(pthread_cond_broadcast(&state.change) == 0);
    while (state.waits < 2)
        assert(pthread_cond_wait(&state.change, &state.lock) == 0);
    assert(!state.proceed && !state.checked && state.output == 0);
    state.token = token;
    state.proceed = true;
    assert(pthread_cond_broadcast(&state.change) == 0);
    while (!state.checked)
        assert(pthread_cond_wait(&state.change, &state.lock) == 0);
    assert(pthread_mutex_unlock(&state.lock) == 0);

    void *result = NULL;
    assert(join(token, &result) == 0);
    assert(result == &state.output && *(int *)result == 42);
    assert(join(token, &result) == ESRCH && result == &state.output);
    assert(atomic_load_explicit(&cleaned, memory_order_relaxed) == 1);
    assert(LLMLANG_ERRNO == 72);

    /* Work and notification arrive before the second worker enters its wait. */
    state.check_live_join = false;
    state.waits = 0;
    assert(pthread_cond_broadcast(&state.change) == 0);
    assert(start(&token, NULL, entry, &state) == 0);
    assert(join(token, NULL) == 0);
    assert(state.waits == 0 && state.output == 42);
    assert(atomic_load_explicit(&cleaned, memory_order_relaxed) == 2);
    check_concurrent_joins();
    assert(atomic_load_explicit(&cleaned, memory_order_relaxed) == 3);
    check_deferred_join(false);
    check_deferred_join(true);
    assert(llmlang_c_language_thread() == 57 && LLMLANG_ERRNO == 72);
    assert(pthread_key_delete(cleanup_key) == 0);
    assert(pthread_cond_destroy(&state.change) == 0);
    assert(pthread_mutex_destroy(&state.lock) == 0);
}}
""")
    level = "O3" if optimize else "O0"
    binary = root / f"pthread_consumer_{level}"
    with step("compiler", f"compile-pthread-consumer-{level}"):
        subprocess.run(["cc", "-std=c17", f"-{level}", "-Wall", "-Wextra", "-Werror", "-pthread",
                        "-I", header.parent, source, library, "-o", binary], check=True, timeout=30)
    with step("scenario", f"run-pthread-consumer-{level}"):
        subprocess.run([binary], check=True, timeout=10)
    build_start_fault(root, binary, level)
    run_pthread_fault(root, binary, level, "start-retry", """
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>

int pthread_create(pthread_t *thread, const pthread_attr_t *attr,
                   void *(*entry)(void *), void *context)
{
    static _Atomic int refused;
    if (!atomic_exchange_explicit(&refused, 1, memory_order_relaxed)) {
        errno = EBUSY;
        return EPERM;
    }
    int (*start)(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *) =
        dlsym(RTLD_NEXT, "pthread_create");
    if (start == NULL)
        abort();
    return start(thread, attr, entry, context);
}
""", "expect-failure", "retry")
    run_pthread_fault(root, binary, level, "join-errno", """
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdlib.h>

int pthread_join(pthread_t thread, void **result)
{
    int (*join)(pthread_t, void **) = dlsym(RTLD_NEXT, "pthread_join");
    if (join == NULL)
        abort();
    int status = join(thread, result);
    errno = EAGAIN;
    return status;
}
""")


def build_start_fault(root, binary, level):
    run_pthread_fault(root, binary, level, "start", """
#include <errno.h>
#include <pthread.h>
int pthread_create(pthread_t *thread, const pthread_attr_t *attr,
                   void *(*entry)(void *), void *context) {
    (void)thread;
    (void)attr;
    (void)entry;
    (void)context;
    errno = EBUSY;
    return EAGAIN;
}
""", "expect-failure")


def run_pthread_fault(root, binary, level, name, source, *arguments):
    injector = root / f"pthread_{name}_fault.c"
    injector.write_text(source)
    library = root / f"libpthread_{name}_fault_{level}.so"
    with step("compiler", f"compile-pthread-{name}-fault-{level}"):
        subprocess.run(["cc", f"-{level}", "-shared", "-fPIC", injector, "-ldl", "-o", library],
                       check=True, timeout=30)
    with step("scenario", f"run-pthread-{name}-fault-{level}"):
        subprocess.run([binary, *arguments], check=True, timeout=10,
                       env={**os.environ, "LD_PRELOAD": str(library)})
