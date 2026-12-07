#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdlib.h>

struct Destination {
    void *(*entry)(void *);
    void *argument;
};

static atomic_uint finished;
static _Thread_local int *destination_tls;
static _Thread_local int saw_task_slot;

int *__llmlang_context_v1_task_errno_slot(void)
{
    int *(*locate)(void) = dlsym(RTLD_NEXT, "__llmlang_context_v1_task_errno_slot");
    if (locate == NULL)
        abort();
    int *slot = locate();
    if (destination_tls != NULL && slot != NULL && slot != destination_tls)
        saw_task_slot = 1;
    return slot;
}


static void *check_worker_errno(void *argument)
{
    struct Destination start = *(struct Destination *)argument;
    free(argument);
    int *slot = llmlang_c_errno_location();
    if (slot == NULL || *slot != 0)
        abort();
    *slot = 101;
    destination_tls = slot;
    void *result = start.entry(start.argument);
    if (!saw_task_slot || llmlang_c_errno_location() != slot || *slot != 101)
        abort();
    atomic_fetch_add_explicit(&finished, 1, memory_order_relaxed);
    return result;
}

int pthread_create(pthread_t *thread, const pthread_attr_t *attributes,
                   void *(*entry)(void *), void *argument)
{
    int (*create)(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *) =
        dlsym(RTLD_NEXT, "pthread_create");
    if (create == NULL)
        abort();
    struct Destination *start = malloc(sizeof *start);
    if (start == NULL)
        return EAGAIN;
    *start = (struct Destination){.entry = entry, .argument = argument};
    int status = create(thread, attributes, check_worker_errno, start);
    if (status != 0)
        free(start);
    return status;
}

__attribute__((destructor))
static void verify_destination_was_started(void)
{
    if (atomic_load_explicit(&finished, memory_order_relaxed) != 1)
        abort();
}
