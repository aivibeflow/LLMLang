/* Pause the disposable daemon after its existing timing checkpoint is written. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

ssize_t write(int fd, const void *buffer, size_t length) {
    static ssize_t (*real_write)(int, const void *, size_t);
    if (real_write == NULL) {
        real_write = dlsym(RTLD_NEXT, "write");
        if (real_write == NULL)
            _exit(94);
    }
    ssize_t result = real_write(fd, buffer, length);
    const char *checkpoint = getenv("LLMLANG_RECOVERY_CHECKPOINT");
    if (checkpoint != NULL && result > 0
        && memmem(buffer, (size_t)result, checkpoint, strlen(checkpoint)) != NULL
        && memmem(buffer, (size_t)result, "\"category\":\"mcp-stage\"", 22) != NULL)
        raise(SIGSTOP);
    return result;
}
