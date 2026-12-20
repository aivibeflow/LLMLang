#include <stdint.h>

typedef uint32_t (*Entry)(uint32_t, uint32_t, uint32_t, void (*)(uint32_t), uint32_t *);
extern uint32_t probe_0(uint32_t, uint32_t, uint32_t, void (*)(uint32_t), uint32_t *);
int bench(Entry, const char *);

int main(int argc, char **argv) {
    return argc == 2 ? bench(probe_0, argv[1]) : 1;
}
