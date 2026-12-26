// Native Linux header comparison only. No system call or pointer escape.
#include <assert.h>
#include <netinet/in.h>
#include <poll.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>
#include <sys/socket.h>

int main(void) {
    int fds[2] = {-1, -1};
    struct pollfd item = {.fd = fds[0], .events = POLLIN, .revents = 0};
    assert(sizeof(fds) == 8 && sizeof(fds[0]) == 4);
    assert(sizeof(item) == 8 && _Alignof(struct pollfd) == 4 && POLLIN == 1);
    assert(offsetof(struct pollfd, fd) == 0 && sizeof(item.fd) == 4);
    assert(offsetof(struct pollfd, events) == 4 && sizeof(item.events) == 2);
    assert(offsetof(struct pollfd, revents) == 6 && sizeof(item.revents) == 2);
    assert(sizeof(struct sockaddr_in) == 16 && sizeof(socklen_t) == 4);
    assert(offsetof(struct sockaddr_in, sin_family) == 0);
    assert(offsetof(struct sockaddr_in, sin_port) == 2);
    assert(offsetof(struct sockaddr_in, sin_addr) == 4);
    // These arrays come from the MCP decoder. Check both levels of termination.
    const char *args[] = {arg0, arg1, arg2, NULL};
    const char *env[] = {NULL};
    assert(sizeof(args) == 32 && sizeof(env) == 8 && !args[3] && !env[0]);
    assert(sizeof(path) == 8 && !memcmp(path, "/bin/sh", 8));
    assert(sizeof(arg0) == 3 && !memcmp(args[0], "sh", 3));
    assert(sizeof(arg1) == 3 && !memcmp(args[1], "-c", 3));
    assert(sizeof(arg2) == 8 && !memcmp(args[2], "exit 23", 8));
}
