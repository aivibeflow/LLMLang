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

int owner_prepare(int value)
{
    owner = pthread_self();
    errno = value;
    return 0;
}

int blocking_failure(int value)
{
    if (pthread_equal(pthread_self(), owner) || errno != 0)
        return -2;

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
