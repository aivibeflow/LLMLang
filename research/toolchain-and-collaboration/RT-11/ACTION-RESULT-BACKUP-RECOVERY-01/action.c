#include "choice.h"

_Static_assert(sizeof(int) == 4, "fixture requires a 32-bit int");

int choose_number(int value) {
    return value < 0 ? 37 : 81;
}
