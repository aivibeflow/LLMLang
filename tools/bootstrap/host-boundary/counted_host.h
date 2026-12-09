#ifndef LLMLANG_BOOTSTRAP_COUNTED_HOST_H
#define LLMLANG_BOOTSTRAP_COUNTED_HOST_H

#include <stdint.h>

/* Supplied by the program. Args omit argv[0] and remain borrowed during the call. */
int32_t llmlang_bootstrap_program(uint64_t count, char *const *args);

/* Set bytes only on success. Return its byte length, or a negative errno. */
int64_t llmlang_bootstrap_arg_at(char *const *args, uint64_t count, uint64_t index,
                                const uint8_t **bytes);

/* One transfer. Return its byte count, or a negative errno. */
int64_t llmlang_bootstrap_read(uint8_t *bytes, uint64_t capacity);
int64_t llmlang_bootstrap_write(int32_t stream, const uint8_t *bytes, uint64_t length);

#endif
