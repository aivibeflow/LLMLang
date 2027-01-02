#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static int descriptors[3] = {-1, -1, -1};
static int ever_acquired[3];

static void require(int condition) {
    if (!condition) {
        fputs("Unexpected cleanup descriptor state\n", stderr);
        _Exit(111);
    }
}

static int is_open(int fd) {
    if (fd < 0) {
        return 0;
    }
    errno = 0;
    int status = fcntl(fd, F_GETFD);
    require(status >= 0 || errno == EBADF);
    return status >= 0;
}

static int live_mask(void) {
    int mask = 0;
    for (int slot = 0; slot < 3; slot++) {
        if (is_open(descriptors[slot])) {
            mask |= 1 << slot;
        }
    }
    return mask;
}

int observe_cleanup_event(int event) {
    if (event >= 100 && event <= 102) {
        int slot = event - 100;
        require(!ever_acquired[slot]);
        descriptors[slot] = open("/dev/null", O_RDONLY | O_CLOEXEC);
        require(descriptors[slot] >= 0);
        require(is_open(descriptors[slot]));
        ever_acquired[slot] = 1;
    } else if (event >= 200 && event <= 202) {
        int slot = event - 200;
        int fd = descriptors[slot];
        require(ever_acquired[slot] && is_open(fd));
        require(close(fd) == 0);
        require(!is_open(fd));
    } else {
        require(event == 900 || event == 901 || event == 950 || event == 960);
    }
    printf("e:%d\n", event);
    if (event >= 900) {
        int mask = live_mask();
        require(event != 960 || mask == 0);
        printf("live:%d\n", mask);
    }
    require(fflush(stdout) == 0);
    return event;
}
