#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/syscall.h>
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

int probe_foreign_handoff(int (*attempt)(void))
{
    long before = syscall(SYS_gettid);
    int switched = attempt();
    long after = syscall(SYS_gettid);
    return before > 0 && after == before && switched == 0;
}
