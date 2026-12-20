#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdint.h>
#include <unistd.h>

#ifndef API_VERSION
#error select the fixture provider version
#endif

static int last_fd = -1;
static int held = -1;
static uint16_t expected_token;

uint32_t fixture_revision(void) {
    return API_VERSION;
}

int fixture_probe(void) {
    if (last_fd < 0) return 0;
    if (fcntl(last_fd, F_GETFD) >= 0) return 1;
    return errno == EBADF ? 0 : -1;
}

int fixture_emit(uint32_t request, const char *fixture, uint16_t token,
                 uint8_t *packet, size_t length) {
    if (request > 2 || held >= 0 || !token || length != 5) return 80;
    const uint8_t tag = request == 0 ? 1 : request == 1 || API_VERSION == 1 ? 2 : 3;
    if (request != 1) {
        last_fd = open(fixture, O_RDONLY | O_CLOEXEC);
        if (last_fd < 0) return 81;
        if (tag == 3) {
            held = last_fd;
            expected_token = token;
        } else if (close(last_fd) < 0) {
            return 82;
        }
    }
    packet[0] = tag;
    packet[1] = tag == 3;
    packet[2] = tag == 1 ? 0 : tag == 2 ? 7 : 9;
    packet[3] = tag == 3 ? (uint8_t)token : 0;
    packet[4] = tag == 3 ? (uint8_t)(token >> 8) : 0;
    return 0;
}

int fixture_settle(uint16_t token) {
    if (held < 0) return 5;
    if (token != expected_token) return 6;
    if (close(held) < 0) return 7;
    held = -1;
    expected_token = 0;
    return 0;
}
