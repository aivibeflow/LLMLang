#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>

static pthread_t owner;
static atomic_int entered;
static atomic_int released;
static atomic_int cancelled_failure;
static int cleanups;
static int read_pipe[2];
static char *read_buffer;
static size_t read_count;
static const char *read_payload;
static int read_handle;
static int last_read_handle;
static atomic_long read_worker;

int owner_prepare(int value)
{
    owner = pthread_self();
    errno = value;
    atomic_store_explicit(&entered, 0, memory_order_relaxed);
    atomic_store_explicit(&released, 0, memory_order_relaxed);
    atomic_store_explicit(&cancelled_failure, 0, memory_order_relaxed);
    atomic_store_explicit(&read_worker, 0, memory_order_relaxed);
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

static int read_through_libc(int fd, char *bytes, size_t count, int initial_errno,
                             int expected_errno, int expected_result)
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
        *slot = initial_errno;
        errno = EDOM;
        if (read_bytes(fd, bytes, count) == expected_result && errno == EDOM && *slot == expected_errno)
            status = expected_result;
    }
    return dlclose(library) == 0 ? status : -5;
}

int blocking_libc_failure(int expected)
{
    char byte = 0;
    return read_through_libc(-1, &byte, 1, 0, expected, -1);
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

int prepare_cancelled_read(int count)
{
    int saved = errno;
    if (!pthread_equal(pthread_self(), owner) || read_buffer != NULL ||
        (count != 1 && count != 2) || pipe(read_pipe) != 0)
        return -1;
    read_buffer = calloc((size_t)count, 1);
    if (read_buffer == NULL) {
        close(read_pipe[0]);
        close(read_pipe[1]);
        return -1;
    }
    read_count = (size_t)count;
    read_payload = count == 1 ? "Q" : "RS";
    read_handle = ++last_read_handle;
    atomic_store_explicit(&cancelled_failure, 0, memory_order_relaxed);
    atomic_store_explicit(&read_worker, 0, memory_order_relaxed);
    errno = saved;
    return read_handle;
}

int blocking_cancelled_libc_read(int handle)
{
    if (handle != read_handle || read_buffer == NULL)
        return -1;
    atomic_store_explicit(&read_worker, syscall(SYS_gettid), memory_order_release);
    int marker = read_count == 1 ? 67 : 91;
    int result = read_through_libc(read_pipe[0], read_buffer, read_count, marker, marker, (int)read_count);
    if (result == (int)read_count && memcmp(read_buffer, read_payload, read_count) != 0)
        result = -4;
    atomic_store_explicit(&cancelled_failure, result, memory_order_release);
    return result;
}

int cancelled_read_waiting(int handle)
{
    if (!pthread_equal(pthread_self(), owner) || handle != read_handle || read_buffer == NULL ||
        atomic_load_explicit(&cancelled_failure, memory_order_acquire) != 0)
        return -1;
    long worker = atomic_load_explicit(&read_worker, memory_order_acquire);
    if (worker == 0)
        return 0;
    if (worker < 0)
        return -1;
    char path[64];
    snprintf(path, sizeof path, "/proc/self/task/%ld/syscall", worker);
    int saved = errno;
    FILE *file = fopen(path, "r");
    if (file == NULL)
        return -1;
    long call;
    unsigned long fd, address, count;
    int fields = fscanf(file, "%ld %lx %lx %lx", &call, &fd, &address, &count);
    int ok = !ferror(file);
    ok &= fclose(file) == 0;
    errno = saved;
    if (!ok)
        return -1;
    return fields == 4 && call == SYS_read && fd == (unsigned long)read_pipe[0] &&
           address == (uintptr_t)read_buffer && count == read_count;
}

int release_cancelled_read(int handle)
{
    if (!pthread_equal(pthread_self(), owner) || handle != read_handle || read_buffer == NULL)
        return -1;
    return write(read_pipe[1], read_payload, read_count) == (ssize_t)read_count ? 1 : -1;
}

int record_cancelled_cleanup(int handle, int errno_difference)
{
    if (!pthread_equal(pthread_self(), owner))
        abort();
    int expected = handle == 0 ? -1 : (int)read_count;
    if (handle != read_handle || errno_difference != 0 ||
        atomic_load_explicit(&cancelled_failure, memory_order_acquire) != expected)
        return cleanups = -1;
    if (read_buffer != NULL) {
        free(read_buffer);
        read_buffer = NULL;
        read_handle = 0;
        int read_status = close(read_pipe[0]);
        int write_status = close(read_pipe[1]);
        if (read_status != 0 || write_status != 0)
            return cleanups = -1;
    }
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
