#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static volatile sig_atomic_t signal_seen;
static volatile sig_atomic_t notice_fd = -1;

static void on_signal(int signal)
{
    const int saved_errno = errno;
    (void)signal;
    signal_seen = 1;
    if (notice_fd >= 0) {
        const char notice = 'S';
        if (write(notice_fd, &notice, 1) != 1)
            _exit(1);
    }
    errno = saved_errno;
}

static void install_handler(bool restart)
{
    struct sigaction action = {.sa_handler = on_signal, .sa_flags = restart ? SA_RESTART : 0};
    assert(sigemptyset(&action.sa_mask) == 0);
    assert(sigaction(SIGUSR1, &action, NULL) == 0);
    sigset_t signals;
    assert(sigemptyset(&signals) == 0);
    assert(sigaddset(&signals, SIGUSR1) == 0);
    assert(sigprocmask(SIG_UNBLOCK, &signals, NULL) == 0);
}

static void wait_for_read(pid_t child, int fd)
{
    char path[64];
    assert(snprintf(path, sizeof path, "/proc/%ld/syscall", (long)child) < (int)sizeof path);
    const struct timespec interval = {.tv_nsec = 1000000};
    for (int attempt = 0; attempt < 2000; ++attempt) {
        FILE *file = fopen(path, "r");
        assert(file);
        long operation;
        unsigned long argument;
        int fields = fscanf(file, "%ld %lx", &operation, &argument);
        assert(!ferror(file));
        assert(fclose(file) == 0);
        if (fields == 2 && operation == SYS_read && argument == (unsigned long)fd)
            return;
        nanosleep(&interval, NULL);
    }
    assert(!"child did not reach the blocking read");
}

static void join_child(pid_t child)
{
    int status;
    assert(waitpid(child, &status, 0) == child);
    assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
}

static void check_read(bool restart, bool llmlang)
{
    int data[2], notice[2];
    assert(pipe(data) == 0 && pipe(notice) == 0);
    pid_t child = fork();
    assert(child >= 0);
    if (child == 0) {
        assert(close(data[1]) == 0 && close(notice[0]) == 0);
        notice_fd = notice[1];
        install_handler(restart);
        char byte = '?';
        LLMLANG_ERRNO = 41;
        errno = 73;
        ssize_t count = llmlang ? llmlang_c_read(data[0], &byte, 1) : read(data[0], &byte, 1);
        const int error = llmlang ? LLMLANG_ERRNO : errno;
        assert(signal_seen);
        if (restart) {
            assert(count == 1 && byte == 'R');
            assert(error == (llmlang ? 41 : 73));
        } else {
            assert(count == -1 && error == EINTR && byte == '?');
        }
        assert(llmlang ? errno == 73 : LLMLANG_ERRNO == 41);
        _exit(0);
    }
    assert(close(data[0]) == 0 && close(notice[1]) == 0);
    wait_for_read(child, data[0]);
    assert(kill(child, SIGUSR1) == 0);
    struct pollfd ready = {.fd = notice[0], .events = POLLIN};
    assert(poll(&ready, 1, 2000) == 1 && (ready.revents & POLLIN));
    char signal_byte;
    assert(read(notice[0], &signal_byte, 1) == 1 && signal_byte == 'S');
    if (restart) {
        wait_for_read(child, data[0]);
        assert(write(data[1], "R", 1) == 1);
    }
    join_child(child);
    assert(close(notice[0]) == 0 && close(data[1]) == 0);
}

static void wait_for_full_pipe(int fd, int capacity)
{
    const struct timespec interval = {.tv_nsec = 1000000};
    for (int attempt = 0; attempt < 2000; ++attempt) {
        int available;
        assert(ioctl(fd, FIONREAD, &available) == 0);
        if (available == capacity)
            return;
        nanosleep(&interval, NULL);
    }
    assert(!"child did not fill the pipe");
}

static void check_partial_write(bool llmlang)
{
    int data[2];
    assert(pipe(data) == 0);
    const int capacity = fcntl(data[1], F_GETPIPE_SZ);
    assert(capacity > 0);
    pid_t child = fork();
    assert(child >= 0);
    if (child == 0) {
        assert(close(data[0]) == 0);
        install_handler(false);
        const size_t requested = (size_t)capacity + 1;
        char *buffer = malloc(requested);
        assert(buffer);
        memset(buffer, 'W', requested);
        LLMLANG_ERRNO = 41;
        errno = 73;
        ssize_t count = llmlang ? llmlang_c_write(data[1], buffer, requested)
                                : write(data[1], buffer, requested);
        assert(signal_seen && count == capacity);
        assert(LLMLANG_ERRNO == 41 && errno == 73);
        free(buffer);
        _exit(0);
    }
    assert(close(data[1]) == 0);
    wait_for_full_pipe(data[0], capacity);
    assert(kill(child, SIGUSR1) == 0);
    join_child(child);
    char buffer[4096];
    int total = 0;
    ssize_t count;
    while ((count = read(data[0], buffer, sizeof buffer)) > 0) {
        for (ssize_t i = 0; i < count; ++i)
            assert(buffer[i] == 'W');
        total += (int)count;
    }
    assert(count == 0 && total == capacity);
    assert(close(data[0]) == 0);
}

int main(void)
{
    check_read(false, false);
    check_read(true, false);
    check_partial_write(false);
    check_read(false, true);
    check_read(true, true);
    check_partial_write(true);
}
