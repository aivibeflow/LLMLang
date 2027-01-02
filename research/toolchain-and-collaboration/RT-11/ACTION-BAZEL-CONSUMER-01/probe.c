#include <stdio.h>

long registry_action_value(long input);

int main(void) {
    const long inputs[] = {-53, -1, 0, 1, 61};
    for (unsigned int i = 0; i < sizeof inputs / sizeof inputs[0]; ++i) {
        printf("%ld\n", registry_action_value(inputs[i]));
    }
}
