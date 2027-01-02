/* Fixed public descriptor-transport fixture for Linux x86-64. */
#define _GNU_SOURCE

#include <errno.h>
#include <fcntl.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

#define ALLOW(syscall_number) \
    BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, (syscall_number), 0, 1), \
    BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW)

static int restrict_fixture(void)
{
    struct sock_filter instructions[] = {
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, arch)),
        BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, AUDIT_ARCH_X86_64, 1, 0),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS),
        BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
        ALLOW(SYS_read),
        ALLOW(SYS_write),
        ALLOW(SYS_exit),
        ALLOW(SYS_exit_group),
        BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EACCES),
    };
    const struct sock_fprog policy = {
        .len = sizeof(instructions) / sizeof(instructions[0]),
        .filter = instructions,
    };
    if (prctl(PR_SET_NO_NEW_PRIVS, 1L, 0L, 0L, 0L) != 0)
        return -1;
    return prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &policy);
}

static int write_all(int fd, const char *data, size_t bytes)
{
    while (bytes) {
        const ssize_t written = write(fd, data, bytes);
        if (written < 0 && errno == EINTR)
            continue;
        if (written <= 0)
            return -1;
        data += written;
        bytes -= (size_t)written;
    }
    return 0;
}

static int observe_input(int input)
{
    char buffer[4096];
    for (;;) {
        const ssize_t bytes = read(input, buffer, sizeof(buffer));
        if (bytes < 0 && errno == EINTR)
            continue;
        if (bytes <= 0)
            return bytes == 0 ? 0 : -1;
        if (write_all(STDOUT_FILENO, buffer, (size_t)bytes) != 0)
            return -1;
    }
}

int main(int argc, char *argv[])
{
    if (argc != 7)
        return 1;
    const int brief = atoi(argv[1]);
    const int project = atoi(argv[2]);
    const int output = atoi(argv[3]);
    const char *public_marker = argv[4];
    const char *inert_evaluator_marker = argv[5];
    const char *submission = argv[6];
    const size_t length = strlen(submission);
    struct stat observation;
    if ((fcntl(brief, F_GETFL) & O_ACCMODE) != O_RDONLY ||
        (fcntl(project, F_GETFL) & O_ACCMODE) != O_RDONLY)
        return 2;
    if ((fcntl(output, F_GETFL) & O_ACCMODE) != O_WRONLY)
        return 3;
    if (syscall(SYS_newfstatat, AT_FDCWD, public_marker, &observation, 0) != 0)
        return 4;
    if (restrict_fixture() != 0)
        return 5;
    errno = 0;
    if (syscall(SYS_newfstatat, AT_FDCWD, inert_evaluator_marker, &observation, 0) != -1 ||
        errno != EACCES)
        return 6;
    if (observe_input(brief) != 0 || observe_input(project) != 0)
        return 7;
    return write_all(output, submission, length) == 0 ? 0 : 8;
}
