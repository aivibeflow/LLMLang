#include <stdio.h>

int rt20_mark(int event) {
    static const char markers[] = "?FTP";
    if (event < 1 || event > 3) {
        return -1;
    }
    putchar(markers[event]);
    return fflush(stdout);
}
