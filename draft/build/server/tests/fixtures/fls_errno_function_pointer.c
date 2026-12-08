#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <stdint.h>
#include <stdlib.h>

typedef int32_t (*errno_callback)(int32_t *, int32_t, int32_t);

static int32_t update_task_errno(int32_t *task_slot, int32_t expected, int32_t replacement)
{
    const char *path = getenv("LLMLANG_TEST_LIBC_PATH");
    assert(path != NULL);
    void *library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    assert(library != NULL);
    int32_t *(*locate)(void) = dlsym(library, "llmlang_c_errno_location");
    assert(locate != NULL);

    int32_t *active = locate();
    assert(active != NULL && active == task_slot && active != &errno);
    assert(*active == expected);
    errno = EDOM;
    *active = replacement;
    assert(locate() == active && errno == EDOM);
    assert(dlclose(library) == 0);
    return 1;
}

errno_callback find_task_errno_callback(int32_t unused)
{
    (void)unused;
    return update_task_errno;
}
