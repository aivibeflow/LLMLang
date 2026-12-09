/* Exercise the counted host's I/O failure boundary with a one-byte payload. */
#include "counted_host.h"

#include <errno.h>
#include <signal.h>
#include <stddef.h>
#include <unistd.h>

int32_t llmlang_bootstrap_program(uint64_t count, char *const *args)
{
    (void)args;
    if (count != 0)
        return 1;

    uint8_t byte;
    int64_t read_count = llmlang_bootstrap_read(&byte, 1);
    if (read_count == -EBADF)
        return 2;
    if (read_count != 1)
        return 3;

    int64_t written = llmlang_bootstrap_write(STDOUT_FILENO, &byte, 1);
    if (written == -EPIPE || written == -ENOSPC)
        return 2;
    return written == 1 ? 0 : 3;
}

#ifdef LLMLANG_BOOTSTRAP_HOST_NO_ENTRY
/* Process startup for this test executable only. The host helpers keep their
 * existing behavior when linked into a program with another signal policy. */
int main(int argc, char **argv)
{
    struct sigaction action = {.sa_handler = SIG_IGN};
    if (sigemptyset(&action.sa_mask) != 0 || sigaction(SIGPIPE, &action, NULL) != 0)
        return 3;
    if (argc == 0)
        return llmlang_bootstrap_program(0, NULL);
    return llmlang_bootstrap_program((uint64_t)(argc - 1), argv + 1);
}
#endif
