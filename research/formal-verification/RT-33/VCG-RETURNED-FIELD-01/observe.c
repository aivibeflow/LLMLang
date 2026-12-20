/* Run the actual ordinary exported C declaration for all pairs of bytes. */
#include <stdint.h>
#include <stdio.h>

int main(void)
{
    for (unsigned int value = 0; value <= UINT8_MAX; ++value) {
        for (unsigned int stamp = 0; stamp <= UINT8_MAX; ++stamp) {
            __auto_type result = llmlang_c_returned_field((uint8_t)value, (uint8_t)stamp);
            const uint16_t advanced = result.llmlang_field_advanced;
            if (putchar(advanced & 255u) == EOF || putchar(advanced >> 8) == EOF ||
                putchar(result.llmlang_field_preserved) == EOF)
                return 1;
        }
    }
    return fflush(stdout) == EOF;
}
