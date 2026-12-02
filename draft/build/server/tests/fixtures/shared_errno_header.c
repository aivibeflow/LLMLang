#include <stddef.h>

/* The scheduler uses this operation to select and restore the active slot. */
extern int *__llmlang_context_v1_swap_errno(int *slot);

int main(void)
{
    int *worker = llmlang_c_errno_location();
    if (worker == NULL || &errno != worker || errno != 0)
        return 1;
    LLMLANG_ERRNO = 87;

    /* A live task slot stays in scope until the provider restores the worker. */
    int task = 61;
    int *previous = __llmlang_context_v1_swap_errno(&task);
    int *active = llmlang_c_errno_location();
    int task_selected = active == &task && active != worker && &errno == &task && errno == 61;
    if (task_selected)
        LLMLANG_ERRNO = 73;
    int *left = __llmlang_context_v1_swap_errno(previous);
    if (previous != NULL || left != &task || !task_selected || task != 73)
        return 2;

    if (llmlang_c_errno_location() != worker || &errno != worker || errno != 87)
        return 3;
    return 0;
}
