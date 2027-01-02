#include "choice.h"
#include <stdio.h>

int main(void) {
    const int inputs[] = {-53, -1, 0, 1, 61};
    for (unsigned i = 0; i < sizeof(inputs) / sizeof(inputs[0]); i++)
        printf("%d\n", choose_number(inputs[i]));
    return 0;
}
