#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef int *(*errno_location_fn)(void);

static void *open_library(const char *path)
{
    void *handle = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (handle == NULL) {
        fprintf(stderr, "%s: %s\n", path, dlerror());
        exit(EXIT_FAILURE);
    }
    return handle;
}

static void *lookup_from(void *library, const char *name, const char *path)
{
    void *symbol = dlsym(library, name);
    Dl_info info;
    assert(symbol != NULL && dladdr(symbol, &info) != 0);
    assert(strcmp(info.dli_fname, path) == 0);
    return symbol;
}

int main(int argc, char **argv)
{
    assert(argc == 4);
    void *original = open_library(argv[1]);
    errno_location_fn locate =
        (errno_location_fn)lookup_from(original, "llmlang_c_errno_location", argv[1]);
    lookup_from(original, "__llmlang_context_v1_thread_errno_slot", argv[3]);

    int *slot = locate();
    assert(slot != NULL && slot != &errno && *slot == 0);
    *slot = EDOM;

    void *renamed = open_library(argv[2]);
    errno_location_fn locate_renamed =
        (errno_location_fn)lookup_from(renamed, "llmlang_c_current_errno", argv[2]);
    lookup_from(renamed, "__llmlang_context_v1_thread_errno_slot", argv[3]);

    errno = ERANGE;
    assert(locate_renamed() == slot && *locate_renamed() == EDOM);
    *locate_renamed() = EINVAL;
    assert(locate() == slot && *locate() == EINVAL && errno == ERANGE);

    assert(dlclose(original) == 0);
    assert(locate_renamed() == slot && *locate_renamed() == EINVAL);
    assert(dlclose(renamed) == 0);
    return 0;
}
