#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/syscall.h>
#include <unistd.h>

uint64_t probe_shared_errno(int expected, int expected_error)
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

int probe_delegated_errno(int destination)
{
    long worker = syscall(SYS_gettid);
    if (worker <= 0 || worker == destination)
        return -2;
    return probe_shared_errno(0, EBADF) == 0 ? -3 : -1;
}

int probe_foreign_handoff(int (*attempt)(void))
{
    long before = syscall(SYS_gettid);
    int switched = attempt();
    long after = syscall(SYS_gettid);
    return before > 0 && after == before && switched == 0;
}
