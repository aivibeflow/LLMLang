#include <unistd.h>
#include <stdint.h>
int64_t rt_seek(int fd, int64_t offset, int whence) { return lseek(fd, offset, whence); }
int rt_close(int fd) { return close(fd); }
