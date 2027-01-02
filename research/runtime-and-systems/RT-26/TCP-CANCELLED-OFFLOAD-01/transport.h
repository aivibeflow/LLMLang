/* Private Linux TCP observation. No kernel or external traffic policy changes. */
#include <arpa/inet.h>
#include <linux/tcp.h>
#include <stddef.h>
#include <sys/ioctl.h>

static int sockets[2];
static int alias_fd;
static uint64_t cookies[3];
static const char fixture_bytes[] = "ABCDEFG";
static unsigned char peek_bytes[2], drain_bytes[7];
static int drain_count, drain_calls;
static int transport_count;
static struct tcp_info sender_base, receiver_base;
static struct {
    int code, tid, queue, alias_queue;
    uint64_t receiver_payload, alias_payload, sender_acked, sender_retrans;
} transport[9];

static struct tcp_info info(int fd)
{
    struct tcp_info value = {0};
    socklen_t size = sizeof value;
    if (getsockopt(fd, IPPROTO_TCP, TCP_INFO, &value, &size) != 0
        || size < offsetof(struct tcp_info, tcpi_bytes_retrans) + sizeof value.tcpi_bytes_retrans)
        abort();
    return value;
}

static uint64_t socket_cookie(int fd)
{
    uint64_t cookie = 0;
    socklen_t size = sizeof cookie;
    if (getsockopt(fd, SOL_SOCKET, SO_COOKIE, &cookie, &size) != 0 || size != sizeof cookie)
        abort();
    return cookie;
}

static int queued(int fd)
{
    int value = -1;
    if (ioctl(fd, FIONREAD, &value) != 0 || value < 0)
        abort();
    return value;
}

static void setup_transport(void)
{
    int listener = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    struct sockaddr_in address = {
        .sin_family = AF_INET, .sin_port = 0, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)
    };
    socklen_t size = sizeof address;
    if (listener < 0 || bind(listener, (struct sockaddr *)&address, size) != 0
        || listen(listener, 1) != 0 || getsockname(listener, (struct sockaddr *)&address, &size) != 0)
        abort();
    sockets[0] = socket(AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0);
    if (sockets[0] < 0 || connect(sockets[0], (struct sockaddr *)&address, size) != 0)
        abort();
    sockets[1] = accept4(listener, NULL, NULL, SOCK_CLOEXEC);
    if (sockets[1] < 0 || close(listener) != 0 || (alias_fd = dup(sockets[1])) < 0)
        abort();
    cookies[0] = socket_cookie(sockets[0]);
    cookies[1] = socket_cookie(sockets[1]);
    cookies[2] = socket_cookie(alias_fd);
    if (cookies[1] != cookies[2] || cookies[0] == cookies[1])
        abort();
    sender_base = info(sockets[0]);
    receiver_base = info(sockets[1]);
}

static void sample_transport(int code)
{
    if (transport_count >= (int)(sizeof transport / sizeof transport[0]))
        abort();
    const int index = transport_count++;
    const struct tcp_info sender = info(sockets[0]);
    const struct tcp_info receiver = info(sockets[1]);
    const struct tcp_info alias = info(alias_fd);
    transport[index].code = code;
    transport[index].tid = (int)gettid();
    transport[index].queue = queued(sockets[1]);
    transport[index].alias_queue = queued(alias_fd);
    transport[index].receiver_payload = receiver.tcpi_bytes_received - receiver_base.tcpi_bytes_received;
    transport[index].alias_payload = alias.tcpi_bytes_received - receiver_base.tcpi_bytes_received;
    transport[index].sender_acked = sender.tcpi_bytes_acked - sender_base.tcpi_bytes_acked;
    transport[index].sender_retrans = sender.tcpi_bytes_retrans - sender_base.tcpi_bytes_retrans;
}

static int send_and_peek(int payload)
{
    int sent = 0;
    while (sent < payload) {
        const ssize_t amount = send(sockets[0], fixture_bytes + sent, (size_t)(payload - sent), MSG_NOSIGNAL);
        if (amount <= 0)
            abort();
        sent += (int)amount;
    }
    const struct timespec pause = {.tv_nsec = 1000000};
    for (int step = 0; step < 2000; ++step) {
        if (queued(sockets[1]) == payload
            && info(sockets[0]).tcpi_bytes_acked - sender_base.tcpi_bytes_acked == (uint64_t)payload)
            break;
        if (step == 1999)
            abort();
        nanosleep(&pause, NULL);
    }
    sample_transport(12);
    const ssize_t amount = recv(alias_fd, peek_bytes, sizeof peek_bytes, MSG_PEEK | MSG_DONTWAIT);
    if (amount != (ssize_t)sizeof peek_bytes)
        abort();
    sample_transport(13);
    return (int)amount;
}

static void drain_remaining(int residual)
{
    while (drain_count < residual) {
        const ssize_t amount = recv(sockets[1], drain_bytes + drain_count,
                                    (size_t)(residual - drain_count), MSG_DONTWAIT);
        if (amount <= 0)
            abort();
        drain_count += (int)amount;
        ++drain_calls;
    }
    sample_transport(14);
}

static void print_transport(void)
{
    printf(",\"cookies\":[%llu,%llu,%llu],\"peek_bytes\":[%u,%u],\"observer_drain_calls\":%d,\"observer_bytes\":[",
           (unsigned long long)cookies[0], (unsigned long long)cookies[1], (unsigned long long)cookies[2],
           peek_bytes[0], peek_bytes[1], drain_calls);
    for (int i = 0; i < drain_count; ++i)
        printf("%s%u", i ? "," : "", drain_bytes[i]);
    printf("],\"tcp\":[");
    for (int i = 0; i < transport_count; ++i) {
        printf("%s[%d,%d,%d,%d,%llu,%llu,%llu,%llu]", i ? "," : "", transport[i].code, transport[i].tid,
               transport[i].queue, transport[i].alias_queue, (unsigned long long)transport[i].receiver_payload,
               (unsigned long long)transport[i].alias_payload, (unsigned long long)transport[i].sender_acked,
               (unsigned long long)transport[i].sender_retrans);
    }
    puts("]}");
}
