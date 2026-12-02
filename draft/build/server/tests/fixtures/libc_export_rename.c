#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <stddef.h>

int main(int argc, char **argv)
{
    assert(argc == 4);

    int *slot = llmlang_c_current_errno();
    assert(slot != NULL);
    *slot = 41;
    errno = EDOM;
    char byte = 'Q';
    assert(llmlang_c_read(-1, &byte, 1) == -1);
    assert(llmlang_c_current_errno() == slot && *slot == EBADF);
    assert(byte == 'Q' && errno == EDOM);

    void *original = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    void *renamed = dlopen(argv[2], RTLD_NOW | RTLD_LOCAL);
    void *erased = dlopen(argv[3], RTLD_NOW | RTLD_LOCAL);
    assert(original != NULL && renamed != NULL && erased != NULL);
    assert(dlsym(original, "llmlang_c_errno_location") != NULL);
    assert(dlsym(original, "llmlang_c_current_errno") == NULL);
    assert(dlsym(renamed, "llmlang_c_errno_location") == NULL);
    assert(dlsym(renamed, "llmlang_c_current_errno") == (void *)llmlang_c_current_errno);
    assert(dlsym(erased, "llmlang_c_errno_location") == NULL);
    assert(dlsym(erased, "llmlang_c_current_errno") == NULL);
    assert(dlsym(erased, "llmlang_c_read") != NULL);
    assert(dlclose(erased) == 0 && dlclose(renamed) == 0 && dlclose(original) == 0);
    return 0;
}
