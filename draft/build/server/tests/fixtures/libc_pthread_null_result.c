#include <assert.h>
#include <errno.h>
#include <stddef.h>
#include <stdint.h>

static void *return_null(void *context)
{
    int *published = context;
    *published = 42;
    return NULL;
}

int main(void)
{
    int published = 0;
    void *result = &published;
    uint64_t token;
    int *slot = llmlang_c_errno_location();
    assert(slot != NULL && slot != &errno);

    LLMLANG_ERRNO = ERANGE;
    errno = EDOM;
    assert(llmlang_c_pthread_create(&token, NULL, return_null, &published) == 0);
    assert(errno == EDOM && LLMLANG_ERRNO == ERANGE);

    assert(llmlang_c_pthread_join(token, &result) == 0);
    assert(result == NULL && published == 42);
    assert(errno == EDOM && LLMLANG_ERRNO == ERANGE);
    return 0;
}
