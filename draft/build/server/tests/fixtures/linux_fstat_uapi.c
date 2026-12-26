#include <asm/stat.h>
#include <asm/unistd.h>
#include <stddef.h>
#include <stdint.h>

#if !defined(__linux__) || !defined(__x86_64__) || !defined(__LP64__)
#error "Linux x86-64 LP64 required"
#endif

_Static_assert(__NR_fstat == 5, "wrong syscall number");
_Static_assert(sizeof(struct stat) == 144, "wrong native output extent");
_Static_assert(_Alignof(struct stat) == 8, "wrong native output alignment");
_Static_assert(offsetof(struct stat, st_mode) == 24, "wrong mode byte offset");
_Static_assert(sizeof(((struct stat *)0)->st_mode) == sizeof(uint32_t), "wrong mode width");
