#define _POSIX_C_SOURCE 200809L
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <sys/types.h>
#include <time.h>

static pthread_t owner;
static atomic_int entered;
static atomic_int released;
static atomic_int cancelled_failure;
static int cleanups;

int owner_prepare(int value)
{
    owner = pthread_self();
    errno = value;
    atomic_store_explicit(&entered, 0, memory_order_relaxed);
    atomic_store_explicit(&released, 0, memory_order_relaxed);
    atomic_store_explicit(&cancelled_failure, 0, memory_order_relaxed);
    cleanups = 0;
    return 0;
}

static int wait_for_sibling(void)
{
    struct timespec start, now;
    if (clock_gettime(CLOCK_MONOTONIC, &start) != 0)
        return -3;
    atomic_store_explicit(&entered, 1, memory_order_release);
    while (!atomic_load_explicit(&released, memory_order_acquire)) {
        const struct timespec delay = { .tv_nsec = 1000000 };
        nanosleep(&delay, NULL);
        if (clock_gettime(CLOCK_MONOTONIC, &now) != 0 || now.tv_sec - start.tv_sec >= 4)
            return -4;
    }
    return 0;
}

int blocking_failure(int value)
{
    if (pthread_equal(pthread_self(), owner) || errno != 0)
        return -2;
    int status = wait_for_sibling();
    if (status != 0)
        return status;
    errno = value;
    return -1;
}

int sibling_release(int expected_errno)
{
    if (!pthread_equal(pthread_self(), owner) || errno != expected_errno)
        return -1;
    if (!atomic_load_explicit(&entered, memory_order_acquire))
        return 0;

    atomic_store_explicit(&released, 1, memory_order_release);
    return 1;
}

int blocking_libc_failure(int expected)
{
    if (pthread_equal(pthread_self(), owner))
        return -2;

    const char *path = getenv("LLMLANG_TEST_BLOCKING_LIBC_PATH");
    void *library = path == NULL ? NULL : dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (library == NULL)
        return -3;

    int *(*locate)(void) = dlsym(library, "llmlang_c_errno_location");
    ssize_t (*read_bytes)(int, void *, size_t) = dlsym(library, "llmlang_c_read");
    int *slot = locate == NULL ? NULL : locate();
    int status = -4;
    if (slot != NULL && slot != &errno && *slot == 0 && read_bytes != NULL) {
        char byte = 0;
        errno = EDOM;
        if (read_bytes(-1, &byte, 1) == -1 && errno == EDOM && *slot == expected)
            status = -1;
    }
    return dlclose(library) == 0 ? status : -5;
}

int blocking_cancelled_libc_failure(int expected)
{
    int status = pthread_equal(pthread_self(), owner) ? -2 : wait_for_sibling();
    if (status == 0)
        status = blocking_libc_failure(expected);
    atomic_store_explicit(&cancelled_failure, status, memory_order_release);
    return status;
}

int cancelled_offload_started(int expected_owner_errno)
{
    if (!pthread_equal(pthread_self(), owner) || errno != expected_owner_errno ||
        atomic_load_explicit(&cancelled_failure, memory_order_acquire) != 0)
        return -1;
    return atomic_load_explicit(&entered, memory_order_acquire);
}

int record_cancelled_cleanup(int errno_difference)
{
    if (!pthread_equal(pthread_self(), owner))
        abort();
    if (errno_difference != 0 ||
        atomic_load_explicit(&cancelled_failure, memory_order_acquire) != -1)
        return cleanups = -1;
    if (cleanups >= 0)
        ++cleanups;
    return cleanups;
}

int cancelled_cleanups(int unused)
{
    (void)unused;
    if (!pthread_equal(pthread_self(), owner))
        abort();
    return cleanups;
}
