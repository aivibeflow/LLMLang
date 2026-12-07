#include <assert.h>
#include <pthread.h>
#include <stddef.h>
#include <stdint.h>

extern int *__llmlang_context_v1_swap_errno(int *slot);
extern int *__llmlang_context_v1_errno_location(void);

struct worker {
    int *parent_slot;
    int base;
};

static void *check_worker(void *argument)
{
    struct worker *worker = argument;
    int *worker_slot = llmlang_c_errno_location();
    assert(worker_slot && worker_slot != worker->parent_slot);
    assert(llmlang_c_errno_get() == 0);
    for (int i = 1; i <= 4096; ++i) {
        int value = worker->base + i;
        llmlang_c_errno_set(value);
        int task_errno = 0;
        assert(__llmlang_context_v1_swap_errno(&task_errno) == NULL);
        llmlang_c_errno_set(-value);
        assert(llmlang_c_errno_get() == -value && task_errno == -value);
        assert(__llmlang_context_v1_swap_errno(NULL) == &task_errno);
        assert(llmlang_c_errno_location() == worker_slot);
        assert(llmlang_c_errno_get() == value && *worker_slot == value);
    }
    return NULL;
}

int main(void)
{
    int task_errno = 0;
    int nested_errno = 0;
    int *thread_slot = llmlang_c_errno_location();
    assert(thread_slot && *thread_slot == 0);
    assert(__llmlang_context_v1_errno_location() == thread_slot);
    *thread_slot = 19;
    assert(llmlang_c_errno_get() == 19);
    assert(__llmlang_context_v1_swap_errno(&task_errno) == NULL);
    assert(llmlang_c_errno_location() == &task_errno);
    assert(__llmlang_context_v1_errno_location() == &task_errno);
    llmlang_c_errno_set(INT32_MIN);
    assert(__llmlang_context_v1_swap_errno(&nested_errno) == &task_errno);
    assert(llmlang_c_errno_location() == &nested_errno);
    llmlang_c_errno_set(INT32_MAX);
    assert(__llmlang_context_v1_swap_errno(&task_errno) == &nested_errno);
    assert(nested_errno == INT32_MAX && llmlang_c_errno_get() == INT32_MIN);
    assert(__llmlang_context_v1_swap_errno(NULL) == &task_errno);
    assert(llmlang_c_errno_location() == thread_slot && *thread_slot == 19);

    pthread_t threads[4];
    struct worker workers[4];
    for (int i = 0; i < 4; ++i) {
        workers[i] = (struct worker){thread_slot, 8192 * (i + 1)};
        assert(pthread_create(&threads[i], NULL, check_worker, &workers[i]) == 0);
    }
    for (int i = 0; i < 4; ++i)
        assert(pthread_join(threads[i], NULL) == 0);
    assert(llmlang_c_errno_location() == thread_slot && llmlang_c_errno_get() == 19);
}
