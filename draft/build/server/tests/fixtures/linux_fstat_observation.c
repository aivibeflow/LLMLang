#define _DEFAULT_SOURCE
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#if !defined(__linux__) || !defined(__x86_64__) || !defined(__LP64__)
#error "Linux x86-64 LP64 required"
#endif

enum { OUTPUT_BYTES = 144, MODE_OFFSET = 24 };
struct guarded_output {
    uint64_t before;
    _Alignas(8) unsigned char output[OUTPUT_BYTES];
    uint64_t after;
};
static const uint64_t before = UINT64_C(0x13579bdf2468ace0);
static const uint64_t after = UINT64_C(0x2468ace013579bdf);

_Static_assert(sizeof(long) * CHAR_BIT == 64, "raw result must be a signed 64-bit word");
_Static_assert(offsetof(struct guarded_output, output) == sizeof(uint64_t), "leading guard adjacency");
_Static_assert(offsetof(struct guarded_output, after) == sizeof(uint64_t) + OUTPUT_BYTES, "trailing guard adjacency");
_Static_assert(_Alignof(struct guarded_output) == 8, "output object natural alignment");

static long observable_fstat(uint32_t descriptor, unsigned char *output)
{
    long result = 5;
    register unsigned long argument3 __asm__("r10") = 0;
    register unsigned long argument4 __asm__("r8") = 0;
    register unsigned long argument5 __asm__("r9") = 0;
    __asm__ volatile("syscall"
        : "+a"(result)
        : "D"((unsigned long)descriptor), "S"(output), "d"(0UL),
          "r"(argument3), "r"(argument4), "r"(argument5)
        : "rcx", "r11", "memory", "cc");
    return result;
}

static void reset(struct guarded_output *frame)
{
    frame->before = before;
    memset(frame->output, 0xa5, sizeof(frame->output));
    frame->after = after;
}

static void check_guards(const struct guarded_output *frame)
{
    assert(frame->before == before);
    assert(frame->after == after);
}

static void check_success(int descriptor, uint32_t expected_type, uint32_t expected_permissions)
{
    struct guarded_output frame;
    struct stat libc_observation;
    uint32_t observed_mode;
    reset(&frame);
    assert(fstat(descriptor, &libc_observation) == 0);
    assert(observable_fstat((uint32_t)descriptor, frame.output) == 0);
    memcpy(&observed_mode, frame.output + MODE_OFFSET, sizeof(observed_mode));
    assert(observed_mode == (uint32_t)libc_observation.st_mode);
    assert((observed_mode & S_IFMT) == expected_type);
    assert((observed_mode & 0777) == expected_permissions);
    check_guards(&frame);
}

int main(void)
{
    char directory[] = "fixture-XXXXXX";
    char path[sizeof(directory) + sizeof("/file")];
    assert(mkdtemp(directory) != NULL);
    assert(chmod(directory, 0700) == 0);
    assert(snprintf(path, sizeof(path), "%s/file", directory) > 0);
    int descriptor = open(path, O_CREAT | O_EXCL | O_RDWR | O_CLOEXEC, 0600);
    assert(descriptor >= 0);
    assert(fchmod(descriptor, 0640) == 0);
    assert(unlink(path) == 0);
    check_success(descriptor, S_IFREG, 0640);
    assert(close(descriptor) == 0);

    int directory_descriptor = open(directory, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    assert(directory_descriptor >= 0);
    check_success(directory_descriptor, S_IFDIR, 0700);
    assert(close(directory_descriptor) == 0);
    assert(rmdir(directory) == 0);

    struct guarded_output rejected;
    reset(&rejected);
    assert(observable_fstat(UINT32_MAX, rejected.output) == -EBADF);
    check_guards(&rejected);
    /* The output bytes have no postcondition on a negative return. */
    puts("regular fd, directory fd, invalid fd, copy bounds and raw status observed");
}
