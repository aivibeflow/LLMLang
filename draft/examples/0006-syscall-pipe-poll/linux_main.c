/* Linux x86-64. Compile with the package's generated C header. */
#include <fcntl.h>
#include <poll.h>
#include <unistd.h>

int main(void)
{
    int pair[2] = {-1, -1};
    int created = pipe2(pair, O_CLOEXEC);
    if (created < 0)
        return 1;

    int initial = -1, written = -1, ready = -1, count = -1;
    unsigned char byte = 0;
    struct pollfd entry = {.fd = pair[0], .events = POLLIN};
    if (llmlang_c_pair_prefix(created, sizeof pair, true) &&
        llmlang_c_pair_fields(pair[0], pair[1]) &&
        llmlang_c_poll_frame(pair[0], entry.fd, entry.events,
                             offsetof(struct pollfd, revents), sizeof entry.revents, true)) {
        initial = poll(&entry, 1, 10);
        if (llmlang_c_poll_continue(false, 10, initial, entry.revents)) {
            written = write(pair[1], "x", 1);
            if (written == 1) {
                ready = poll(&entry, 1, 1000);
                if (llmlang_c_poll_continue(true, 1000, ready, entry.revents))
                    count = read(pair[0], &byte, 1);
            }
        }
    }
    int output = close(pair[1]);
    int input = close(pair[0]);
    return llmlang_c_pipe_exit(initial, written, ready, entry.revents, count, byte, output, input);
}
