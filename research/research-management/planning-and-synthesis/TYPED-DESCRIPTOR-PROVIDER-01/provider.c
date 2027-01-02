#define _GNU_SOURCE
#include <errno.h>
#include <unistd.h>

static int duplications;
static int releases;

int study_dup2(int from, int to)
{
    ++duplications;
    return dup2(from, to) < 0 ? errno : 0;
}

int study_dup3(int from, int to)
{
    ++duplications;
    return dup3(from, to, 0) < 0 ? errno : 0;
}

int study_release(int fd)
{
    ++releases;
    return close(fd) < 0 ? errno : 0;
}

int study_event_count(int operation)
{
    return operation == 1 ? duplications : releases;
}
