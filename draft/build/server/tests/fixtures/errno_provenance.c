#include <assert.h>
#include <pthread.h>
#include <stddef.h>

static _Thread_local int thread_errno;

static void *check_worker(void *parent_slot)
{
    int *local_slot = llmlang_c_select_errno(NULL, &thread_errno);
    assert((void *)local_slot != parent_slot);
    assert(*local_slot == 0);
    *local_slot = 37;
    assert(llmlang_c_select_errno(NULL, &thread_errno) == local_slot);
    assert(thread_errno == 37);
    return NULL;
}

int main(void)
{
    int first_task_errno = 0;
    int second_task_errno = 0;
    int *thread_slot = llmlang_c_select_errno(NULL, &thread_errno);
    assert(thread_slot == &thread_errno);
    assert(llmlang_c_select_errno(NULL, NULL) == NULL);
    assert(llmlang_c_select_errno(&first_task_errno, NULL) == &first_task_errno);
    assert(llmlang_c_select_errno(thread_slot, thread_slot) == thread_slot);
    *thread_slot = 19;
    assert(llmlang_c_select_errno(&first_task_errno, thread_slot) == &first_task_errno);
    *llmlang_c_select_errno(&first_task_errno, thread_slot) = 5;
    *llmlang_c_select_errno(&second_task_errno, thread_slot) = 11;
    assert(*llmlang_c_select_errno(&first_task_errno, thread_slot) == 5);
    assert(*llmlang_c_select_errno(&second_task_errno, thread_slot) == 11);
    assert(*llmlang_c_select_errno(NULL, thread_slot) == 19);

    pthread_t worker;
    assert(pthread_create(&worker, NULL, check_worker, thread_slot) == 0);
    assert(pthread_join(worker, NULL) == 0);
    assert(*thread_slot == 19);
}
