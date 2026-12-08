#include <assert.h>
#include <stddef.h>
#include <stdint.h>

/* The scheduler uses this operation to select and restore the active slot. */
extern int *__llmlang_context_v1_swap_errno(int *slot);

static int32_t inner_callback(int32_t *slot)
{
    assert(slot == &errno && *slot == 79);
    LLMLANG_ERRNO = 89;
    return 101;
}

static int32_t outer_callback(int32_t *slot)
{
    assert(slot == &errno && *slot == 73);
    int nested = 79;
    int *outer = __llmlang_context_v1_swap_errno(&nested);
    assert(outer == slot);

    int32_t value = llmlang_c_invoke_errno(inner_callback, 89);
    int *left = __llmlang_context_v1_swap_errno(outer);
    assert(value == 101 && left == &nested && nested == 89);
    assert(&errno == outer && errno == 73);
    LLMLANG_ERRNO = 67;
    return 103;
}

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
    int *host = __errno_location();
    assert(host != worker && host != &task);
    *host = EDOM;

    int32_t callback_result = -1;
    if (task_selected) {
        LLMLANG_ERRNO = 73;
        callback_result = llmlang_c_invoke_errno(outer_callback, 67);
    }
    int *left = __llmlang_context_v1_swap_errno(previous);
    if (previous != NULL || left != &task || !task_selected || task != 67 || callback_result != 103)
        return 2;

    if (llmlang_c_errno_location() != worker || &errno != worker || errno != 87 || *host != EDOM)
        return 3;
    return 0;
}
