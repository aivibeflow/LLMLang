#include <stdint.h>
#ifdef ALIAS
typedef uint16_t Tagged;
typedef uint16_t Dense;
#else
typedef struct { uint16_t code; } Tagged;
typedef struct { uint16_t code; } Dense;
#endif

enum Tag { absent, empty, byte
#ifdef NEW
    , future
#endif
};

/* The old handler deliberately has no future case. */
int old(enum Tag tag) {
    switch (tag) {
    case absent: return 0;
    case empty: return 1;
    case byte: return 2;
    }
    return -1;
}

extern int consume(Tagged);
/* Only the alias version should accept implicit substitution. */
int bind_code(Dense value) {
#ifdef SUBSTITUTE
    return consume(value);
#else
    (void)value;
    return consume((Tagged){1});
#endif
}
