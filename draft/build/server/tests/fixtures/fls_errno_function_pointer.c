#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <unistd.h>

typedef int32_t (*errno_callback)(int32_t *, int32_t, int32_t);

extern int *__llmlang_context_v1_thread_errno_slot(void);

int32_t task_errno_worker_id(int32_t unused)
{
    (void)unused;
    long tid = syscall(SYS_gettid);
    assert(tid > 0 && tid <= INT32_MAX);
    return (int32_t)tid;
}

int32_t exchange_task_host_errno(int32_t value)
{
    int32_t previous = errno;
    errno = value;
    return previous;
}

int32_t exchange_task_worker_errno(int32_t value)
{
    int *slot = __llmlang_context_v1_thread_errno_slot();
    int32_t previous = *slot;
    *slot = value;
    return previous;
}

/* Keep loader work outside every task and fiber execution interval.
 * Only the accessor is shared. Resolve the active slot anew on each call. */
static void *library;
static int32_t *(*locate)(void);

__attribute__((constructor)) static void open_test_libc(void)
{
    const char *path = getenv("LLMLANG_TEST_LIBC_PATH");
    assert(path != NULL);
    library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    assert(library != NULL);
    locate = dlsym(library, "llmlang_c_errno_location");
    assert(locate != NULL);
}

__attribute__((destructor)) static void close_test_libc(void)
{
    assert(dlclose(library) == 0);
}

static int32_t update_current_errno(int32_t *slot, int32_t expected, int32_t replacement,
                                    bool worker_fallback)
{
    int host_before = errno;
    int32_t worker = task_errno_worker_id(0);
    int *worker_slot = __llmlang_context_v1_thread_errno_slot();
    int worker_before = *worker_slot;
    int32_t *active = locate();
    assert(active != NULL && active == slot && active != &errno);
    assert((active == worker_slot) == worker_fallback);
    assert(*active == expected);
    errno = EDOM;
    *active = replacement;
    assert(locate() == active && errno == EDOM);
    assert(task_errno_worker_id(0) == worker);
    assert(*worker_slot == (worker_fallback ? replacement : worker_before));
    errno = host_before;
    return worker;
}

int32_t update_task_errno(int32_t *slot, int32_t expected, int32_t replacement)
{
    return update_current_errno(slot, expected, replacement, false);
}

static int32_t update_worker_errno(int32_t *slot, int32_t expected, int32_t replacement)
{
    return update_current_errno(slot, expected, replacement, true);
}

errno_callback find_task_errno_callback(int32_t unused)
{
    (void)unused;
    return update_task_errno;
}

errno_callback find_worker_errno_callback(int32_t unused)
{
    (void)unused;
    return update_worker_errno;
}
