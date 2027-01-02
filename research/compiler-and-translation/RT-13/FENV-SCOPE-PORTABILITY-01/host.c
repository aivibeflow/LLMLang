#include <fenv.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const int modes[] = {FE_TONEAREST, FE_UPWARD, FE_DOWNWARD, FE_TOWARDZERO};

double add_runtime(double left, double right);

static void check(int status) {
    if (status != 0) {
        fputs("fenv operation failed\n", stderr);
        exit(EXIT_FAILURE);
    }
}

static unsigned round_index(void) {
    int mode = fegetround();
    for (unsigned index = 0; index < sizeof(modes) / sizeof(modes[0]); index++) {
        if (mode == modes[index]) {
            return index;
        }
    }
    return 99;
}

static unsigned flags(void) {
    int mask = fetestexcept(FE_ALL_EXCEPT);
    return ((mask & FE_INVALID) != 0)
        | (((mask & FE_DIVBYZERO) != 0) << 1)
        | (((mask & FE_OVERFLOW) != 0) << 2)
        | (((mask & FE_UNDERFLOW) != 0) << 3)
        | (((mask & FE_INEXACT) != 0) << 4);
}

static double from_bits(uint64_t bits) {
    double value;
    memcpy(&value, &bits, sizeof(value));
    return value;
}

static uint64_t bits_of(double value) {
    uint64_t bits;
    memcpy(&bits, &value, sizeof(bits));
    return bits;
}

static void row(unsigned key) {
    unsigned outer = key % 4;
    unsigned inner = key / 4 % 4;
    unsigned seed = key / 16 % 2;
    unsigned negative = key / 32 % 2;
    unsigned policy = key / 64;
    uint64_t sign = (uint64_t)negative << 63;
    double left = from_bits(sign | UINT64_C(0x3ff0000000000000));
    double right = from_bits(sign | UINT64_C(0x3ca0000000000000));
    fenv_t saved;
    check(fesetround(modes[outer]));
    check(feclearexcept(FE_ALL_EXCEPT));
    if (seed) {
        check(feraiseexcept(FE_DIVBYZERO));
    }
    unsigned before_flags = flags();
    check(feholdexcept(&saved));
    unsigned held_flags = flags();
    unsigned held_round = round_index();
    check(fesetround(modes[inner]));
    unsigned inner_round = round_index();
    uint64_t inner_bits = bits_of(add_runtime(left, right));
    unsigned inner_flags = flags();
    switch (policy) {
    case 0:
        check(fesetenv(&saved));
        break;
    case 1:
        check(feupdateenv(&saved));
        break;
    case 2:
        check(fesetround(modes[outer]));
        break;
    }
    unsigned after_round = round_index();
    unsigned after_flags = flags();
    uint64_t after_bits = bits_of(add_runtime(left, right));
    unsigned sentinel_flags = flags();
    printf("%u %u %u %u %u %016" PRIx64 " %u %u %u %016" PRIx64 " %u\n",
           key, before_flags, held_flags, held_round, inner_round, inner_bits,
           inner_flags, after_round, after_flags, after_bits, sentinel_flags);
}

int main(int argc, char **argv) {
    if (argc != 2) {
        return EXIT_FAILURE;
    }
    unsigned offset = (unsigned)strtoul(argv[1], NULL, 10);
    for (unsigned index = 0; index < 192; index++) {
        row((index * 53 + offset) % 192);
    }
    check(fesetenv(FE_DFL_ENV));
    return EXIT_SUCCESS;
}
