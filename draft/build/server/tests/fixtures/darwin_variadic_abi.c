/* A freestanding call-site witness. No SDK headers or link step are needed. */
extern int open(const char *, int, ...);
extern int fcntl(int, int, ...);
extern int floating_prefix(float, int, ...);
extern int spilling_prefix(int, int, int, int, int, int, int, int, int, int, ...);

int call_open(const char *path) {
    return open(path, 0x200, 0640);
}

int call_fcntl_tail(void) {
    return fcntl(3, 67, 17);
}

int call_fcntl_empty(void) {
    return fcntl(3, 3);
}

int call_floating(float named, float anonymous) {
    return floating_prefix(named + named, 19, anonymous, (unsigned short)23);
}

int call_spill(void) {
    return spilling_prefix(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 71, 72);
}
