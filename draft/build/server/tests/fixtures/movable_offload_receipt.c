#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <unistd.h>

extern int *__llmlang_context_v1_thread_errno_slot(void);

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pid_t source;
static pid_t destination;
static uintptr_t task;
static uintptr_t source_tls;
static uintptr_t destination_tls;
static bool saw_failure;
static bool saw_applied;

int *__llmlang_context_v1_task_errno_slot(void)
{
    int *(*locate)(void) = dlsym(RTLD_NEXT, "__llmlang_context_v1_task_errno_slot");
    assert(locate != NULL);
    int *slot = locate();
    if (slot == NULL)
        return NULL;

    assert(pthread_mutex_lock(&lock) == 0);
    if (!saw_applied) {
        pid_t worker = gettid();
        uintptr_t fallback = (uintptr_t)__llmlang_context_v1_thread_errno_slot();
        assert(worker > 0 && fallback != 0 && fallback != (uintptr_t)slot);
        if (source == 0) {
            source = worker;
            source_tls = fallback;
            task = (uintptr_t)slot;
        }
        assert(task == (uintptr_t)slot);
        if (worker == source) {
            assert(destination == 0 && source_tls == fallback);
        } else {
            if (destination == 0) {
                assert(*slot == 61 && fallback != source_tls);
                destination = worker;
                destination_tls = fallback;
            }
            assert(destination == worker && destination_tls == fallback);
            if (*slot == EBADF) {
                assert(saw_failure);
                saw_applied = true;
            }
        }
    }
    assert(pthread_mutex_unlock(&lock) == 0);
    return slot;
}

void observe_offload_failure(int *slot)
{
    pid_t worker = gettid();
    assert(pthread_mutex_lock(&lock) == 0);
    assert(source > 0 && destination > 0 && worker > 0 && worker != source && worker != destination);
    assert(slot != NULL && *slot == EBADF &&
           slot == __llmlang_context_v1_thread_errno_slot());
    assert((uintptr_t)slot != task && (uintptr_t)slot != source_tls &&
           (uintptr_t)slot != destination_tls);
    assert(!saw_failure);
    saw_failure = true;
    assert(pthread_mutex_unlock(&lock) == 0);
}

__attribute__((destructor))
static void verify_receipt(void)
{
    assert(saw_failure && saw_applied);
}
