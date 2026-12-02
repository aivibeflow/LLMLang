#include <assert.h>
#include <stdbool.h>
#include <stdint.h>

void probe_busy_scheduler(int32_t *slot, int32_t expected, bool (*refuse_native)(void))
{
    assert(llmlang_c_errno_location() == slot && *slot == expected);
    assert(refuse_native());
    assert(llmlang_c_foreign());
    assert(llmlang_c_errno_location() == slot && *slot == expected);
}
