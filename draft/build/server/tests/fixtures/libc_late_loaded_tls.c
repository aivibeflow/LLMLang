#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>

typedef int *(*errno_location_fn)(void);
typedef int (*close_fn)(int);

struct probe {
    pthread_barrier_t barrier;
    errno_location_fn locate;
    errno_location_fn thread_slot;
    close_fn close_fd;
};

struct worker {
    struct probe *probe;
    int seed;
    int host_error;
    bool fail_close;
    uintptr_t address;
};

static void rendezvous(struct probe *probe)
{
    int result = pthread_barrier_wait(&probe->barrier);
    assert(result == 0 || result == PTHREAD_BARRIER_SERIAL_THREAD);
}

static void *lookup_from(void *library, const char *name, const char *path)
{
    void *symbol = dlsym(library, name);
    Dl_info info;
    assert(symbol != NULL && dladdr(symbol, &info) != 0);
    assert(strcmp(info.dli_fname, path) == 0);
    return symbol;
}

static void *check_worker(void *argument)
{
    struct worker *worker = argument;
    struct probe *probe = worker->probe;
    rendezvous(probe); /* This thread is running before libc is loaded. */
    rendezvous(probe); /* The driver has loaded libc and published the symbols. */

    errno = worker->host_error;
    int *slot = probe->locate();
    assert(slot != NULL && slot != &errno);
    assert(probe->thread_slot() == slot);
    worker->address = (uintptr_t)slot;
    rendezvous(probe);
    rendezvous(probe); /* The driver has checked that the slots are distinct. */

    assert(*slot == 0);
    *slot = worker->seed;
    rendezvous(probe); /* Both seeds are installed before the failing call. */

    if (worker->fail_close)
        assert(probe->close_fd(-1) == -1);
    rendezvous(probe);

    assert(probe->locate() == slot && probe->thread_slot() == slot);
    assert(*slot == (worker->fail_close ? EBADF : worker->seed));
    assert(errno == worker->host_error);
    return NULL;
}

int main(int argc, char **argv)
{
    assert(argc == 3);
    struct probe probe;
    struct worker workers[] = {
        { .probe = &probe, .seed = 41, .host_error = EDOM, .fail_close = true },
        { .probe = &probe, .seed = 73, .host_error = ERANGE },
    };
    pthread_t threads[2];
    assert(pthread_barrier_init(&probe.barrier, NULL, 3) == 0);
    for (size_t i = 0; i < 2; ++i)
        assert(pthread_create(&threads[i], NULL, check_worker, &workers[i]) == 0);
    rendezvous(&probe);

    assert(dlopen(argv[2], RTLD_NOW | RTLD_NOLOAD) == NULL);
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(library != NULL);
    probe.locate = (errno_location_fn)lookup_from(library, "llmlang_c_errno_location", argv[1]);
    probe.thread_slot = (errno_location_fn)lookup_from(
        library, "__llmlang_context_v1_thread_errno_slot", argv[2]);
    probe.close_fd = (close_fn)lookup_from(library, "llmlang_c_close", argv[1]);
    rendezvous(&probe);
    rendezvous(&probe);

    /* Compare address identities while both threads are live. */
    assert(workers[0].address != 0 && workers[1].address != 0);
    assert(workers[0].address != workers[1].address);
    rendezvous(&probe);
    rendezvous(&probe);
    rendezvous(&probe);
    for (size_t i = 0; i < 2; ++i)
        assert(pthread_join(threads[i], NULL) == 0);
    assert(pthread_barrier_destroy(&probe.barrier) == 0);
    assert(dlclose(library) == 0);
    return 0;
}
