#include "selected.h"
#include <stdio.h>

int main(void) {
    const int inputs[] = {0, 3, 10};
    printf("%zu\n", sizeof(llmlang_c_header_choice(0)));
    for (unsigned i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++)
        printf("%lld\n", (long long)llmlang_c_header_choice(inputs[i]));
    return 0;
}
