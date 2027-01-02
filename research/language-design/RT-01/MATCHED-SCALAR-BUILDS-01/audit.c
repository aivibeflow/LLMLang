#define _POSIX_C_SOURCE 200809L
#include <dlfcn.h>
#include <stdbool.h>
#include <inttypes.h>
#include <stdio.h>
#include <time.h>

typedef int64_t (*rebate_fn)(int64_t, bool);
typedef int64_t (*quote_fn)(int64_t, int64_t, bool);

static int64_t expected(int64_t gross, bool member, int64_t ordinary) {
    if (!member) {
        return gross >= 1000 ? ordinary : 0;
    }
    if (gross >= 3000) {
        return 250;
    }
    if (gross >= 1000 && gross < ordinary * 12 + 12) {
        return ordinary;
    }
    return gross / 12;
}

static int64_t elapsed_ns(struct timespec start, struct timespec end) {
    return (end.tv_sec - start.tv_sec) * INT64_C(1000000000) + (end.tv_nsec - start.tv_nsec);
}

int main(int argc, char **argv) {
    if (argc != 3) {
        return 1;
    }
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!library) {
        fprintf(stderr, "%s\n", dlerror());
        return 2;
    }
    rebate_fn rebate = (rebate_fn)dlsym(library, "llmlang_c_t04_rebate");
    quote_fn quote = (quote_fn)dlsym(library, "llmlang_c_t04_quote");
    if (!rebate || !quote) {
        fprintf(stderr, "%s\n", dlerror());
        return 3;
    }
    int64_t ordinary;
    if (sscanf(argv[2], "%" SCNd64, &ordinary) != 1) {
        return 4;
    }

    const int repeats = 3;
    int64_t checksum = 0;
    size_t checked = 0;
    struct timespec start, end;
    clock_gettime(CLOCK_MONOTONIC, &start);
    for (int repeat = 0; repeat < repeats; ++repeat) {
        for (int64_t gross = 0; gross <= 40000; ++gross) {
            for (int member = 0; member <= 1; ++member) {
                int64_t actual = rebate(gross, member);
                if (actual != expected(gross, member, ordinary)) {
                    fprintf(stderr, "rebate mismatch: %" PRId64 ", %d, got %" PRId64 "\n", gross, member, actual);
                    return 5;
                }
                checksum += actual;
                ++checked;
            }
        }
        for (int64_t unit = 0; unit <= 2000; ++unit) {
            for (int64_t quantity = 1; quantity <= 20; ++quantity) {
                for (int member = 0; member <= 1; ++member) {
                    int64_t actual = quote(unit, quantity, member);
                    int64_t gross = unit * quantity;
                    if (actual != gross - expected(gross, member, ordinary)) {
                        fprintf(stderr, "quote mismatch: %" PRId64 ", %" PRId64 ", %d\n", unit, quantity, member);
                        return 6;
                    }
                    checksum += actual;
                    ++checked;
                }
            }
        }
    }
    clock_gettime(CLOCK_MONOTONIC, &end);
    printf("{\"checked\":%zu,\"checksum\":%" PRId64 ",\"elapsed_ns\":%" PRId64 "}\n",
           checked, checksum, elapsed_ns(start, end));
    return 0;
}
