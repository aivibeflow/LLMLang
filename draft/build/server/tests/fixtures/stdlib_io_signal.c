#include <errno.h>
#include <signal.h>
#include <unistd.h>

static void acknowledge(int signum)
{
    (void)signum;
    int saved = errno;
    if (write(STDERR_FILENO, "I", 1) != 1)
        _exit(71);
    errno = saved;
}

int install_io_signal_handler(int unused)
{
    (void)unused;
    struct sigaction action = {.sa_handler = acknowledge};
    sigset_t signals;
    if (sigemptyset(&action.sa_mask) != 0 || sigaction(SIGUSR1, &action, 0) != 0 ||
        sigemptyset(&signals) != 0 || sigaddset(&signals, SIGUSR1) != 0 ||
        sigprocmask(SIG_UNBLOCK, &signals, 0) != 0)
        return -1;
    return 0;
}
