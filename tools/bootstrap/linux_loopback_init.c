// PID 1 for the disposable no-NIC QEMU guest only. No mount or host paths.
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <net/if.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <unistd.h>

_Static_assert(sizeof(struct sockaddr_in) == 16 && _Alignof(struct sockaddr_in) == 4, "address");
_Static_assert(offsetof(struct sockaddr_in, sin_port) == 2 &&
               offsetof(struct sockaddr_in, sin_addr) == 4 && sizeof(socklen_t) == 4, "fields");

#define CHECK(test) do { if (!(test)) { \
    dprintf(1, "LLM FAIL line=%d errno=%d\n", __LINE__, errno); \
    for (;;) pause(); \
} } while (0)

// The child runs the unmodified, statically linked historical program.
// A reduced descriptor limit applies only after redirection, before exec.
static void run(const char *path, const char *phase, int limit, int readonly, int expected) {
    int output[2], status;
    CHECK(pipe(output) == 0);
    pid_t child = fork();
    CHECK(child >= 0);
    if (!child) {
        if (dup2(output[readonly ? 0 : 1], 1) != 1 || dup2(output[1], 2) != 2)
            _exit(120);
        close(output[0]);
        close(output[1]);
        if (limit) {
            struct rlimit bound = { limit, limit };
            if (setrlimit(RLIMIT_NOFILE, &bound)) _exit(121);
        }
        char *args[] = { (char *)path, NULL };
        char *env[] = { NULL };
        execve(path, args, env);
        _exit(122);
    }
    CHECK(close(output[1]) == 0);
    unsigned char bytes[64];
    size_t used = 0;
    for (;;) {
        CHECK(used < sizeof bytes);
        ssize_t n = read(output[0], bytes + used, sizeof bytes - used);
        CHECK(n >= 0);
        if (!n) break;
        used += n;
    }
    CHECK(close(output[0]) == 0);
    CHECK(waitpid(child, &status, 0) == child && WIFEXITED(status) && WEXITSTATUS(status) == expected);
    static const unsigned char message[] = "LLMLang TCP echo\x00\xff\n";
    CHECK(used == (expected ? 0 : sizeof message - 1));
    CHECK(!memcmp(bytes, message, used));
    dprintf(1, "LLM %s %s %d %zu\n", path, phase, expected, used);
}

static int endpoint(void) {
    return socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
}

int main(int argc, char **argv) {
    struct utsname u;
    if (getpid() != 1 || argc != 2 || strcmp(argv[1], "llmlang-loopback-v1") ||
        uname(&u) || strcmp(u.release, "6.12.0") || strcmp(u.machine, "x86_64"))
        return 123;
    dprintf(1, "LLM %s %s\n", u.release, u.machine);
    struct sockaddr_in local = { .sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK) };
    struct ifreq lo = { .ifr_name = "lo" };
    int listener = endpoint();
    CHECK(listener == 3);
    CHECK(ioctl(listener, SIOCGIFFLAGS, &lo) == 0);
    CHECK((lo.ifr_flags & IFF_LOOPBACK) && !(lo.ifr_flags & IFF_UP));
    CHECK(bind(listener, (struct sockaddr *)&local, sizeof local) == -1 && errno == EADDRNOTAVAIL);
    dprintf(1, "LLM down EADDRNOTAVAIL\n");
    run("/tcp0", "down", 0, 0, 1);
    run("/tcp3", "down", 0, 0, 1);

    lo.ifr_flags |= IFF_UP;
    CHECK(ioctl(listener, SIOCSIFFLAGS, &lo) == 0);
    CHECK(ioctl(listener, SIOCGIFFLAGS, &lo) == 0 && (lo.ifr_flags & IFF_UP));
    CHECK(bind(listener, (struct sockaddr *)&local, sizeof local) == 0);
    CHECK(listen(listener, 1) == 0);
    struct sockaddr_in assigned;
    memset(&assigned, 0xa5, sizeof assigned);
    socklen_t size = sizeof assigned;
    CHECK(getsockname(listener, (struct sockaddr *)&assigned, &size) == 0);
    CHECK(size == sizeof assigned && assigned.sin_port != 0);
    local.sin_port = assigned.sin_port;
    CHECK(!memcmp(&assigned, &local, size));
    int other = endpoint();
    CHECK(other == 4);
    CHECK(bind(other, (struct sockaddr *)&assigned, size) == -1 && errno == EADDRINUSE);
    CHECK(close(other) == 0);
    // The returned full length can exceed the copied prefix.
    memset(&assigned, 0xa5, sizeof assigned);
    size = 4;
    CHECK(getsockname(listener, (struct sockaddr *)&assigned, &size) == 0);
    CHECK(size == 16 && !memcmp(&assigned, &local, 4));
    for (size_t i = 4; i < sizeof assigned; ++i)
        CHECK(((unsigned char *)&assigned)[i] == 0xa5);
    CHECK(close(listener) == 0);
    dprintf(1, "LLM up IPv4 EADDRINUSE copied=4 reported=16\n");

    const char *programs[] = { "/tcp0", "/tcp3" };
    for (int i = 0; i < 2; ++i) {
        const char *path = programs[i];
        run(path, "limit3", 3, 0, 1);
        run(path, "limit4", 4, 0, 1);
        run(path, "limit5", 5, 0, 1);
        run(path, "readonly", 0, 1, 1);
        run(path, "success", 0, 0, 0);
    }
    dprintf(1, "LLM DONE\n");
    for (;;) pause();
}
