#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

extern int64_t llmlang_c_presence_route(int64_t);
extern uint16_t encode_dense(uint16_t);
extern uint16_t encode_tagged(uint16_t);

typedef struct { uint16_t code; } Dense;
typedef struct { uint16_t code; } Tagged;
typedef struct { uint8_t tag, payload; } Optional;
_Static_assert(sizeof(Tagged) == 2 && sizeof(Dense) == 2 && sizeof(Optional) == 2, "layout");

/* Preserve the entire code through the exported scalar interface. */
static int64_t tagged(Tagged x) { return llmlang_c_presence_route(x.code); }
static int64_t dense(Dense x) { return llmlang_c_presence_route(65536 + (int64_t)x.code); }

/* Reject dirty storage and unrecognized constructors before dispatch. */
static int ordinal(Optional x) {
    switch (x.tag) {
    case 0: case 1: return x.payload == 0 ? x.tag : -1;
    case 2: return 2 + x.payload;
    default: return -1;
    }
}

/* Emit both the supplied encoding and the unprojected return value. */
static void send_value(Optional x, int mode) {
    int index = ordinal(x);
    if (index < 0) { puts("-1 -1"); return; }
    uint16_t code = mode ? encode_dense(index) : encode_tagged(index);
    int64_t result = mode ? dense((Dense){code}) : tagged((Tagged){code});
    printf("%u %lld\n", (unsigned)code, (long long)result);
}

/* One process uses the same linked export for both lanes. */
int main(void) {
    for (int mode = 0; mode <= 1; ++mode) {
        for (unsigned k = 0; k <= UINT16_MAX; ++k) {
            int64_t value = mode ? dense((Dense){k}) : tagged((Tagged){k});
            printf("%u %lld\n", k, (long long)value);
        }
        for (int i = 0; i < 258; ++i)
            send_value((Optional){i < 2 ? i : 2, i < 2 ? 0 : i-2}, mode);
        send_value((Optional){0,1},mode);
        send_value((Optional){1,1},mode);
        send_value((Optional){3,0},mode);
    }
    unsigned mode, tag, payload;
    while (scanf("%u %u %u", &mode, &tag, &payload) == 3)
        send_value((Optional){tag,payload},mode);
    return ferror(stdout) ? EXIT_FAILURE : EXIT_SUCCESS;
}
