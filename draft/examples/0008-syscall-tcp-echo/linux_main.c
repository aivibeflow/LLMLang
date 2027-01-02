/* Linux x86-64. Compile with the package's generated C header. */
#include <arpa/inet.h>
#include <errno.h>
#include <signal.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

static const unsigned char message[] = "LLMLang TCP echo\0\xff\n";
enum { length = sizeof message - 1 };
_Static_assert(length == 19, "the receive contract fixes the message length");

static bool send_all(int fd, const unsigned char bytes[length])
{
    for (int64_t sent = 0; sent < length;) {
        int64_t remaining = llmlang_c_send_extent(length, length, sent, true);
        if (remaining <= 0)
            return false;
        ssize_t written = write(fd, bytes + sent, (size_t)remaining);
        sent = llmlang_c_advance(sent, length, written < 0 ? -errno : written);
        if (sent < 0)
            return false;
    }
    return true;
}

static bool receive_all(int fd, unsigned char bytes[length])
{
    for (int64_t start = 0; start < length;) {
        ssize_t count = read(fd, bytes + start, (size_t)(length - start));
        start = llmlang_c_receive_end(start, count < 0 ? -errno : count,
                                      count > 0 ? count : 0, true);
        if (start < 0)
            return false;
    }
    return memcmp(bytes, message, length) == 0;
}

static int open_socket(void)
{
    int fd = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    return llmlang_c_socket_word(fd < 0 ? -errno : fd);
}

static bool endpoint(int listener, struct sockaddr_in *address)
{
    struct sockaddr *addr = (struct sockaddr *)address;
    socklen_t size = sizeof *address;
    if (bind(listener, addr, size) < 0 || listen(listener, 1) < 0)
        return false;
    int result = getsockname(listener, addr, &size);
    if (!llmlang_c_endpoint_frame(result, sizeof *address, size,
                                  result == 0 ? size : 0, sizeof size, true))
        return false;
    uint32_t padding[2];
    memcpy(padding, address->sin_zero, sizeof padding);
    return llmlang_c_loopback_fields(address->sin_family, address->sin_port,
                                     address->sin_addr.s_addr, padding[0], padding[1]);
}

int main(void)
{
    if (signal(SIGPIPE, SIG_IGN) == SIG_ERR)
        return 1;

    int listener = open_socket();
    if (listener < 0)
        return 1;

    struct sockaddr_in address = {.sin_family = AF_INET,
                                  .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    int client = -1, server = -1;
    if (endpoint(listener, &address)) {
        client = open_socket();
        if (client >= 0 && connect(client, (struct sockaddr *)&address, sizeof address) == 0) {
            int fd = accept(listener, NULL, NULL);
            server = llmlang_c_socket_word(fd < 0 ? -errno : fd);
        }
    }

    int depth = llmlang_c_cleanup_depth(listener, client, server);
    unsigned char received[length], response[length];
    bool exchanged = depth == 3 && send_all(client, message) && receive_all(server, received)
                     && send_all(server, received) && receive_all(client, response)
                     && send_all(STDOUT_FILENO, response);
    int server_closed = server >= 0 ? close(server) : 0;
    int client_closed = client >= 0 ? close(client) : 0;
    int listener_closed = close(listener);
    return llmlang_c_tcp_exit(exchanged, server_closed, client_closed, listener_closed);
}
