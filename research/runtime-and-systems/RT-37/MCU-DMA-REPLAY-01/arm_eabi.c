#include <stddef.h>

/* Supply the aligned copy this freestanding ARM closure needs for the receipt. */
void __aeabi_memcpy4(void *destination, const void *source, size_t bytes) {
    unsigned char *out = destination;
    const unsigned char *in = source;
    for (size_t i = 0; i < bytes; i++)
        out[i] = in[i];
}

/* Supply the aligned clear this freestanding ARM closure needs for initialization. */
void __aeabi_memclr4(void *destination, size_t bytes) {
    unsigned char *out = destination;
    for (size_t i = 0; i < bytes; i++)
        out[i] = 0;
}
