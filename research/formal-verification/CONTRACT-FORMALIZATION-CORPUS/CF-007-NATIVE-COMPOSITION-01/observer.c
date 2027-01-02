#include <stdint.h>

enum { CALLS = 6, FIELDS = 6, RISK = 3 };
static int64_t ledger[CALLS][FIELDS];
static int64_t calls;
static int64_t risk_decision;
static int64_t overflow;

/* Begin one synthetic invocation with its independently assigned risk decision. */
int64_t cf007_reset(int64_t decision) {
    if (decision != 0 && decision != 1)
        return -1;
    risk_decision = decision;
    calls = 0;
    overflow = 0;
    return 0;
}

/* Record the received financial values and call parameters without changing them. */
int64_t cf007_record(int64_t operation, int64_t before, int64_t after,
                     int64_t amount, int64_t fee, int64_t result) {
    if (calls >= CALLS) {
        overflow = 1;
        return -1;
    }
    ledger[calls][0] = operation;
    ledger[calls][1] = before;
    ledger[calls][2] = after;
    ledger[calls][3] = amount;
    ledger[calls][4] = fee;
    ledger[calls][5] = result;
    ++calls;
    return 0;
}

/* Return the staged Boolean after recording the unchanged reserved financial value. */
int64_t cf007_risk(int64_t state, int64_t amount) {
    if (cf007_record(RISK, state, state, amount, 0, risk_decision) != 0)
        return -1;
    return risk_decision;
}

/* Read the independent ledger; all financially meaningful fields cross by value. */
int64_t cf007_sample(int64_t row, int64_t field) {
    if (row == -1) {
        if (field == 0)
            return calls;
        if (field == 1)
            return overflow;
        return -1;
    }
    if (row < 0 || row >= calls || field < 0 || field >= FIELDS)
        return -1;
    return ledger[row][field];
}
