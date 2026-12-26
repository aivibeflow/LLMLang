#include <stdint.h>

typedef struct {
    int64_t calls;
    int64_t gross;
    int64_t quantity;
    int64_t required;
} event;

static int64_t rate(int axis, int64_t gross, int64_t quantity) {
    if (gross < 0 || gross > (axis == 1 ? 45000 : 40000)) return -1;
    if (gross < 1000) return 0;
    switch (axis) {
        case 2: return gross <= 2200 ? 100 : 0;
        case 3: return 75;
        case 4: return gross >= 2500 ? 200 : 100;
        case 5: return quantity >= 5 ? 150 : 100;
        default: return 100;
    }
}

static __attribute__((noinline)) int64_t call_helper(
    event *trace, int axis, int64_t gross, int64_t quantity, int required
) {
    trace->calls++;
    trace->gross = gross;
    trace->quantity = axis == 5 ? quantity : 0;
    trace->required = required;
    return rate(axis, gross, quantity);
}

int64_t direct_rule(int axis, int64_t gross, int64_t quantity) {
    return rate(axis, gross, quantity);
}

/* starter 0 is gross-only; starter 1 already has the nominal helper. */
int64_t starter_quote(int starter, int64_t unit, int64_t quantity, event *trace) {
    *trace = (event){0};
    int64_t gross = unit * quantity;
    return starter == 0 ? gross : gross - call_helper(trace, 0, gross, quantity, 100);
}

/* Omission retains the nominal policy introduced by extraction or carried by replacement. */
int64_t edited_quote(int axis, int mode, int64_t unit, int64_t quantity, event *trace) {
    *trace = (event){0};
    int64_t gross = unit * quantity;
    if (mode == 2) return gross - rate(axis, gross, quantity);
    int selected = mode == 1 ? 0 : axis;
    int required = mode == 3 ? 100 : 100 + selected;
    int64_t operand = mode == 4 ? unit : gross;
    int64_t context = mode == 5 ? 1 : quantity;
    return gross - call_helper(trace, selected, operand, context, required);
}
