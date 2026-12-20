#include "choice.h"

long registry_action_value(long input) {
    return input + CHOICE_BIAS + ORDER_WEIGHT;
}
