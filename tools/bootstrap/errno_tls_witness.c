// Private Linux observation only. Use the generated prototypes verbatim.
#define _GNU_SOURCE
#include "observer.h"
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

#ifdef LINKED
extern int32_t *__llmlang_context_v1_errno_location(void);
#endif

#define ROLE(name) __typeof__(&llmlang_c_##name) name
struct api {
    ROLE(close);
    ROLE(dup);
    ROLE(dup3);
    ROLE(fsync);
    ROLE(ftruncate);
    ROLE(fchmod);
    ROLE(lseek);
    int32_t *(*location)(void);
    int32_t *(*thread)(void);
    int32_t *(*task)(void);
    void *handle;
};
static struct api a, b;
static pthread_barrier_t ready, phase;
static pthread_key_t key;
static atomic_int cleaned;
static void *owner;
static atomic_int cold;

static void *tls_data(void) {
    void *address = NULL;
    assert(!dlinfo(owner, RTLD_DI_TLS_DATA, &address));
    return address;
}
static uintptr_t addresses[5];

static struct api load(const char *path) {
    void *h = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    assert(h);
#define FIND(name) .name = dlsym(h, "llmlang_c_" #name)
    struct api api = {
        FIND(close), FIND(dup), FIND(dup3), FIND(fsync), FIND(ftruncate),
        FIND(fchmod), FIND(lseek),
        .location = dlsym(h, "__llmlang_context_v1_errno_location"),
        .thread = dlsym(h, "__llmlang_context_v1_thread_errno_slot"),
        .task = dlsym(h, "__llmlang_context_v1_task_errno_slot"),
        .handle = h,
    };
    assert(api.close && api.dup && api.dup3 && api.fsync && api.ftruncate &&
           api.fchmod && api.lseek && api.location && api.thread && api.task);
    return api;
}

static void wait_for(pthread_barrier_t *barrier) {
    int rc = pthread_barrier_wait(barrier);
    assert(rc == 0 || rc == PTHREAD_BARRIER_SERIAL_THREAD);
}

static void cleanup(void *ptr) {
    // The observer is still on the originating live thread.
    assert(a.location() == ptr && b.thread() == ptr && *a.location() == EBADF);
    atomic_fetch_add(&cleaned, 1);
}

static void *worker(void *arg) {
    int i = *(int *)arg;
#ifdef LINKED
    int32_t *original = __llmlang_context_v1_errno_location();
    assert(original && !*original);
    *original = 220 + i;
#endif
    if (i < 2) wait_for(&ready);
    wait_for(&phase);
    // Query the loader on this thread, without resolving a TLS symbol.
    void *before = tls_data();
    int32_t *slot = a.location();
    void *after = tls_data();
    assert(after && (!before || before == after));
    if (!before) atomic_fetch_add(&cold, 1);
    assert(slot && !a.task() && b.thread() == slot);
#ifdef LINKED
    assert(slot == original && *slot == 220 + i);
#else
    assert(*slot == 0);
#endif
    assert(!pthread_setspecific(key, slot));
    addresses[i] = (uintptr_t)slot;
    *slot = 100 + i;
    wait_for(&phase);
    assert(*slot == 100 + i);
    wait_for(&phase);
    assert(b.dup(-1) == -1 && *slot == EBADF);
    *slot = 0;
    assert(a.fsync(-1) == -1 && *b.location() == EBADF);
    return NULL;
}

static void success(struct api api) {
    FILE *file = tmpfile();
    assert(file);
    int fd = fileno(file);
    int32_t *slot = api.location();
    *slot = 73;
    int other = api.dup(fd);
    assert(other >= 0 && api.dup3(fd, other, 0) == other);
    assert(api.fchmod(other, 0600u) == 0 && api.ftruncate(other, 7) == 0);
    int64_t offset = (INT64_C(1) << 33) + 3;
    assert(api.lseek(other, offset, SEEK_SET) == offset);
    assert(api.fsync(other) == 0 && api.close(other) == 0 && *slot == 73);
    assert(!fclose(file));
    *slot = 0;
    assert(api.close(-1) == -1 && *slot == EBADF);
    assert(api.dup3(-1, -1, 0) == -1 && *slot == EINVAL);
    assert(api.fchmod(-1, 0600u) == -1 && *slot == EBADF);
    *slot = 0;
    assert(api.ftruncate(-1, 1) == -1 && *slot == EBADF);
    *slot = 0;
    assert(api.lseek(-1, 0, SEEK_SET) == -1 && *slot == EBADF);
}

int main(int argc, char **argv) {
    assert(argc == 3 || argc == 4);
    if (argc == 4) {
        a = load(argv[1]);
        int code = atoi(argv[3]);
        *a.location() = 83;
        assert(a.fsync(-1) == (code ? -1 : 0));
        assert(*a.location() == (code ? code : 83));
        return dlclose(a.handle);
    }
#ifdef LINKED
    int32_t *main_slot = __llmlang_context_v1_errno_location();
    assert(main_slot && !*main_slot);
    *main_slot = 54;
#endif
    assert(!pthread_barrier_init(&ready, NULL, 3));
    assert(!pthread_barrier_init(&phase, NULL, 5));
    assert(!pthread_key_create(&key, cleanup));
    int ids[] = {0, 1, 2, 3};
    pthread_t threads[4];
    for (int wave = 0; wave < 2; ++wave) {
        for (int i = 0; i < 2; ++i)
            assert(!pthread_create(&threads[i], NULL, worker, &ids[i]));
        wait_for(&ready);
        if (!wave) {
            a = load(argv[1]);
            b = load(argv[2]);
            Dl_info info;
            assert(dladdr((void *)a.location, &info));
            owner = dlopen(info.dli_fname, RTLD_NOLOAD | RTLD_NOW);
            assert(owner);
            assert(a.location == b.location && a.thread == b.thread);
            assert(a.location() == b.thread());
#ifdef LINKED
            assert(main_slot == a.location() && *main_slot == 54);
#else
            assert(!*a.location());
#endif
        }
        *a.location() = 42;
        for (int i = 2; i < 4; ++i)
            assert(!pthread_create(&threads[i], NULL, worker, &ids[i]));
        addresses[4] = (uintptr_t)a.location();
        wait_for(&phase);
        wait_for(&phase);
        for (int i = 0; i < 5; ++i)
            for (int j = 0; j < i; ++j) assert(addresses[i] != addresses[j]);
        assert(*b.location() == 42);
        success(a);
        success(b);
        wait_for(&phase);
        for (int i = 0; i < 4; ++i) assert(!pthread_join(threads[i], NULL));
        assert(atomic_load(&cleaned) == 4 * (wave + 1));
    }
    assert(!pthread_key_delete(key));
    assert(!pthread_barrier_destroy(&phase) && !pthread_barrier_destroy(&ready));
    printf("workers without provider TLS data before selector %d/8\n", atomic_load(&cold));
    assert(!dlclose(owner));
    assert(!dlclose(a.handle));
    assert(*b.location() == EBADF);
    return dlclose(b.handle);
}
