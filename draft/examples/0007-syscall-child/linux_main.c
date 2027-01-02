/* Linux x86-64. Compile with the package's generated C header. */
#include <errno.h>
#include <sys/wait.h>
#include <unistd.h>

int main(void)
{
    char *const arguments[] = {"sh", "-c", "exit 23", NULL};
    char *const environment[] = {NULL};
    pid_t child = fork();
    if (child == 0) {
        execve("/bin/sh", arguments, environment);
        _exit(127);
    }

    int32_t pid = llmlang_c_parent_pid(child);
    if (pid == 0)
        return 1;
    int status;
    for (;;) {
        pid_t waited = wait4(pid, &status, 0, NULL);
        int64_t result = waited < 0 ? -errno : waited;
        if (llmlang_c_retry_wait(result, true, waited < 0))
            continue;
        if (!llmlang_c_can_decode(pid, result, waited == pid ? sizeof status : 0,
                                  true, waited == pid))
            return 1;
        return (int)llmlang_c_wait_step(pid, result, status);
    }
}
