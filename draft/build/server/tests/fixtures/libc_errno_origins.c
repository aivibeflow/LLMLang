#include <assert.h>
#include <pthread.h>
#include <stddef.h>

extern int *__llmlang_context_v1_swap_errno(int *slot);

static void *check_worker(void *parent_slot)
{
    int *worker_slot = llmlang_c_errno_location();
    assert(worker_slot && (void *)worker_slot != parent_slot);
    assert(*worker_slot == 0);
    *worker_slot = 37;
    assert(llmlang_c_errno_location() == worker_slot);
    assert(*worker_slot == 37);
    return NULL;
}

int main(void)
{
    int task_errno = 0;
    int nested_errno = 0;
    int *thread_slot = llmlang_c_errno_location();
    assert(thread_slot && *thread_slot == 0);
    *thread_slot = 19;
    assert(__llmlang_context_v1_swap_errno(&task_errno) == NULL);
    assert(llmlang_c_errno_location() == &task_errno);
    *llmlang_c_errno_location() = 5;
    assert(__llmlang_context_v1_swap_errno(&nested_errno) == &task_errno);
    assert(llmlang_c_errno_location() == &nested_errno);
    *llmlang_c_errno_location() = 11;
    assert(__llmlang_context_v1_swap_errno(&task_errno) == &nested_errno);
    assert(nested_errno == 11 && *llmlang_c_errno_location() == 5);
    assert(__llmlang_context_v1_swap_errno(NULL) == &task_errno);
    assert(llmlang_c_errno_location() == thread_slot && *thread_slot == 19);

    pthread_t worker;
    assert(pthread_create(&worker, NULL, check_worker, thread_slot) == 0);
    assert(pthread_join(worker, NULL) == 0);
    assert(llmlang_c_errno_location() == thread_slot && *thread_slot == 19);
}
