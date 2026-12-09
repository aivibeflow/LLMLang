#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

extern int *__llmlang_context_v1_errno_location(void);
extern int *__llmlang_context_v1_swap_errno(int *slot);

static bool read_pipe_byte(ssize_t (*read_bytes)(int, void *, size_t), int *slot, int expected)
{
    int fds[2];
    if (pipe(fds) != 0)
        return false;
    ssize_t queued = write(fds[1], "Q", 1);
    char byte = 0;
    errno = EDOM;
    bool equal = queued == 1 && read_bytes(fds[0], &byte, 1) == 1 && byte == 'Q'
                 && *slot == expected && errno == EDOM;
    close(fds[0]);
    close(fds[1]);
    return equal;
}

static uint64_t observe_errno(int expected, int expected_error, bool read_successfully)
{
    const char *path = getenv("LLMLANG_TEST_LIBC_PATH");
    if (path == NULL)
        return 0;
    void *library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (library == NULL)
        return 0;

    int *(*locate)(void) = dlsym(library, "llmlang_c_errno_location");
    ssize_t (*read_bytes)(int, void *, size_t) = dlsym(library, "llmlang_c_read");
    int *slot = locate == NULL ? NULL : locate();
    int equal = slot != NULL && *slot == expected;
    if (equal && read_successfully)
        equal = read_bytes != NULL && read_pipe_byte(read_bytes, slot, expected);
    if (equal && expected_error != 0) {
        int fds[2];
        int would_block = expected_error == EAGAIN;
        if (would_block && pipe2(fds, O_NONBLOCK) != 0) {
            dlclose(library);
            return 0;
        }
        char byte = 0;
        errno = EDOM;
        equal = read_bytes != NULL && read_bytes(would_block ? fds[0] : -1, &byte, 1) == -1
                && *slot == expected_error && errno == EDOM;
        if (would_block) {
            close(fds[0]);
            close(fds[1]);
        }
    }
    if (equal) {
        const char *observer_path = getenv("LLMLANG_TEST_ERRNO_OBSERVER_PATH");
        void *observer = observer_path == NULL ? NULL : dlopen(observer_path, RTLD_NOW | RTLD_LOCAL);
        if (observer == NULL) {
            equal = 0;
        } else {
            bool (*observe)(int *, int) = dlsym(observer, "llmlang_c_observe_errno");
            int value = expected_error == 0 ? expected : expected_error;
            equal = observe != NULL && observe(slot, value);
            if (dlclose(observer) != 0)
                equal = 0;
        }
    }
    uint64_t address = equal ? (uintptr_t)slot : 0;
    return dlclose(library) == 0 ? address : 0;
}

uint64_t probe_shared_errno(int expected, int expected_error)
{
    return observe_errno(expected, expected_error, false);
}

uint64_t probe_migrated_io(int expected, int worker_errno)
{
    /* Sample the same worker's fallback only in this synchronous C frame. */
    int *task = __llmlang_context_v1_swap_errno(NULL);
    int *worker = __llmlang_context_v1_errno_location();
    bool initial = task != NULL && worker != task && *worker == 0;
    if (initial)
        *worker = worker_errno;
    __llmlang_context_v1_swap_errno(task);
    if (!initial)
        return 0;

    uint64_t address = (uintptr_t)task;
    bool task_ok = observe_errno(expected, 0, true) == address &&
                   probe_shared_errno(expected, EBADF) == address;
    int *saved = __llmlang_context_v1_swap_errno(NULL);
    uint64_t fallback = probe_shared_errno(worker_errno, 0);
    __llmlang_context_v1_swap_errno(saved);
    return task_ok && saved == task && fallback == (uintptr_t)worker ? address : 0;
}

int probe_delegated_errno(int destination)
{
    long worker = syscall(SYS_gettid);
    if (worker <= 0 || worker == destination)
        return -2;
    return probe_shared_errno(0, EBADF) == 0 ? -3 : -1;
}

int probe_checked_movable_receipt(int unused)
{
    (void)unused;
    int result = probe_delegated_errno(0);
    if (result != -1)
        return result;
    void (*observe)(int *) = dlsym(RTLD_DEFAULT, "observe_offload_failure");
    if (observe == NULL)
        return -4;
    observe(__llmlang_context_v1_errno_location());
    return result;
}

int probe_delegated_blocking_read(int fd)
{
    const char *path = getenv("LLMLANG_TEST_LIBC_PATH");
    void *library = path == NULL ? NULL : dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (library == NULL)
        return -1;

    int *(*locate)(void) = dlsym(library, "llmlang_c_errno_location");
    ssize_t (*read_bytes)(int, void *, size_t) = dlsym(library, "llmlang_c_read");
    int *slot = locate == NULL ? NULL : locate();
    int matched = 0;
    if (slot != NULL && slot != &errno && *slot == 0 && read_bytes != NULL) {
        *slot = 67;
        errno = EDOM;
        char byte = 0;
        matched = read_bytes(fd, &byte, 1) == 1 && byte == 'Q' && *slot == 67 && errno == EDOM;
    }
    return dlclose(library) == 0 && matched ? 1 : -2;
}

static int cancel_writer = -1;
static atomic_int cancel_descriptor;
static atomic_long cancel_worker;
static atomic_int cancel_result;

int prepare_fiber_cancel_read(int unused)
{
    (void)unused;
    int pair[2];
    if (pipe(pair) != 0)
        return -1;
    if (pair[0] != STDIN_FILENO) {
        int installed = dup2(pair[0], STDIN_FILENO);
        close(pair[0]);
        if (installed != STDIN_FILENO) {
            close(pair[1]);
            return -1;
        }
    }
    cancel_writer = pair[1];
    return 1;
}

int run_fiber_cancel_read(int descriptor)
{
    atomic_store_explicit(&cancel_descriptor, descriptor, memory_order_relaxed);
    atomic_store_explicit(&cancel_worker, syscall(SYS_gettid), memory_order_release);
    int result = probe_delegated_blocking_read(descriptor);
    atomic_store_explicit(&cancel_result, result, memory_order_release);
    return result;
}

static bool is_blocked_read(long worker, int descriptor)
{
    char path[64];
    snprintf(path, sizeof path, "/proc/self/task/%ld/syscall", worker);
    FILE *status = fopen(path, "r");
    if (status == NULL)
        return false;
    long call;
    unsigned long fd, address, count;
    int fields = fscanf(status, "%ld %lx %lx %lx", &call, &fd, &address, &count);
    return fclose(status) == 0 && fields == 4 && call == SYS_read
        && fd == (unsigned long)descriptor && address != 0 && count == 1;
}

int wait_fiber_cancel_read(int unused)
{
    (void)unused;
    struct timespec start, now;
    if (clock_gettime(CLOCK_MONOTONIC, &start) == 0) {
        do {
            long worker = atomic_load_explicit(&cancel_worker, memory_order_acquire);
            int fd = atomic_load_explicit(&cancel_descriptor, memory_order_relaxed);
            if (worker > 0 && fd >= 3 && is_blocked_read(worker, fd))
                return 1;
            const struct timespec delay = { .tv_nsec = 1000000 };
            nanosleep(&delay, NULL);
        } while (clock_gettime(CLOCK_MONOTONIC, &now) == 0 && now.tv_sec - start.tv_sec < 4);
    }
    close(cancel_writer);
    return -1;
}

int release_fiber_cancel_read(int unused)
{
    (void)unused;
    int fd = atomic_load_explicit(&cancel_descriptor, memory_order_relaxed);
    bool live = atomic_load_explicit(&cancel_result, memory_order_acquire) == 0
        && fcntl(fd, F_GETFD) == FD_CLOEXEC;
    bool wrote = write(cancel_writer, "Q", 1) == 1;
    return close(cancel_writer) == 0 && live && wrote ? 1 : -1;
}

int verify_fiber_cancel_read_closed(int unused)
{
    (void)unused;
    int fd = atomic_load_explicit(&cancel_descriptor, memory_order_relaxed);
    return fd >= 3 && atomic_load_explicit(&cancel_result, memory_order_acquire) == 1
        && fcntl(fd, F_GETFD) == -1 && errno == EBADF ? 1 : -1;
}

int probe_foreign_handoff(uint64_t expected_address, int expected,
                          int (*callback)(uint64_t, int))
{
    int *slot = __llmlang_context_v1_errno_location();
    if ((uintptr_t)slot != expected_address || slot == NULL || slot == &errno ||
        *slot != expected)
        return 0;

    int saved_errno = errno;
    int marker = saved_errno == EDOM ? ERANGE : EDOM;
    errno = marker;
    long before = syscall(SYS_gettid);
    int result = callback(expected_address, expected);
    long after = syscall(SYS_gettid);
    bool unchanged = before > 0 && after == before && errno == marker &&
                     __llmlang_context_v1_errno_location() == slot && *slot == expected;
    errno = saved_errno;
    return result == 0 && unchanged;
}
