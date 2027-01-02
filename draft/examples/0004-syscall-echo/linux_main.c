/* Build with this example's generated C header. The kernel owns each
   buffer loan only until the synchronous call returns. */
#include <errno.h>
#include <inttypes.h>
#include <signal.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

/* syscall(2) converts the kernel's negative return into errno. */
static int64_t raw(long result)
{
    return result < 0 ? -errno : result;
}

static int fail(int64_t result)
{
    int64_t number = llmlang_c_diagnostic_errno(result);
    if (number) {
        char bytes[28];
        int used = snprintf(bytes, sizeof bytes, "Error: Kernel(Errno(%" PRId64 "))\n", number);
        int64_t fd = llmlang_c_diagnostic_fd(result, used);
        if (fd == STDERR_FILENO)
            syscall(SYS_write, STDERR_FILENO, bytes, (size_t)used);
    }
    return 1;
}

int main(void)
{
    unsigned char bytes[8192];
    if (signal(SIGPIPE, SIG_IGN) == SIG_ERR)
        return fail(-errno);
    for (;;) {
        int64_t count = raw(syscall(SYS_read, STDIN_FILENO, bytes, sizeof bytes));
        int64_t limit = llmlang_c_read_window(count, sizeof bytes);
        if (limit == -EINTR)
            continue;
        if (limit < 0)
            return fail(count);
        if (!limit)
            return 0;

        for (int64_t sent = 0; sent < limit;) {
            int64_t length = llmlang_c_send_extent(sizeof bytes, limit, sent, true);
            if (!length)
                return 1;
            int64_t written = raw(syscall(SYS_write, STDOUT_FILENO, bytes + sent, (size_t)length));
            sent = llmlang_c_echo_prefix(count, sent, written);
            if (sent < 0)
                return fail(written);
        }
    }
}
