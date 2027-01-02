/* Build with this example's generated C header. Linux supplies terminated
   path bytes in argv and keeps them alive for both openat calls. */
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <signal.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

static int64_t raw(long result)
{
    return result < 0 ? -errno : result;
}

static void diagnose(int64_t result)
{
    int64_t number = llmlang_c_diagnostic_errno(result);
    if (number) {
        char bytes[28];
        int used = snprintf(bytes, sizeof bytes, "Error: Kernel(Errno(%" PRId64 "))\n", number);
        int64_t fd = llmlang_c_diagnostic_fd(result, used);
        if (fd == STDERR_FILENO)
            syscall(SYS_write, STDERR_FILENO, bytes, (size_t)used);
    }
}

static int64_t transfer(int input, int output)
{
    unsigned char bytes[16384];
    for (;;) {
        int64_t count = raw(syscall(SYS_read, input, bytes, sizeof bytes));
        int64_t limit = llmlang_c_read_window(count, sizeof bytes);
        if (limit == -EINTR)
            continue;
        if (limit <= 0)
            return count;

        for (int64_t sent = 0; sent < limit;) {
            int64_t length = llmlang_c_send_extent(sizeof bytes, limit, sent, true);
            if (!length)
                return 1;
            int64_t written = raw(syscall(SYS_write, output, bytes + sent, (size_t)length));
            sent = llmlang_c_advance(sent, limit, written);
            if (sent < 0)
                return written < 0 ? written : 1;
        }
    }
}

int main(int argc, char **argv)
{
    int status = llmlang_c_check_arity(argc - 1);
    if (status)
        return status;
    if (signal(SIGPIPE, SIG_IGN) == SIG_ERR) {
        diagnose(-errno);
        return 1;
    }

    int64_t input = raw(syscall(SYS_openat, AT_FDCWD, argv[1], O_RDONLY | O_CLOEXEC, 0));
    if (input < 0) {
        diagnose(llmlang_c_copy_open_error(input, 0, false));
        return 1;
    }
    int64_t output = raw(syscall(SYS_openat, AT_FDCWD, argv[2],
                                 O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600));
    if (output < 0) {
        syscall(SYS_close, input);
        diagnose(llmlang_c_copy_open_error(input, output, true));
        return 1;
    }

    /* Never retry a failed close. The transfer error takes precedence. */
    int64_t result = transfer((int)input, (int)output);
    int64_t output_closed = raw(syscall(SYS_close, output));
    int64_t input_closed = raw(syscall(SYS_close, input));
    status = llmlang_c_copy_exit(result, output_closed, input_closed);
    if (status)
        diagnose(llmlang_c_copy_result(result, output_closed, input_closed));
    return status;
}
