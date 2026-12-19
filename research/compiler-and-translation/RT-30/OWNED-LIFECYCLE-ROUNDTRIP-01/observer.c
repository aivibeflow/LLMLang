/* Forward all observed transitions to the unchanged serialized provider. */
#include <stdint.h>

extern uint32_t rt_apply_real(uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
extern uint32_t rt_snapshot(void);
extern void rt_reset(void);

static uint32_t trace[8][7];
static unsigned count;
static unsigned enabled;

uint32_t rt_apply(uint32_t operation, uint32_t actor, uint32_t peer,
                  uint32_t handle, uint32_t payload) {
    uint32_t result = rt_apply_real(operation, actor, peer, handle, payload);
    if (enabled) {
        if (count < 8) {
            uint32_t *row = trace[count];
            row[0] = operation;
            row[1] = actor;
            row[2] = peer;
            row[3] = handle;
            row[4] = payload;
            row[5] = result;
            row[6] = rt_snapshot();
        }
        ++count;
    }
    return result;
}

void prepare_observer(unsigned busy, unsigned observe) {
    rt_reset();
    count = 0;
    enabled = observe;
    if (busy) {
        rt_apply_real(0, 2, 0, 0, 91);
    }
}

unsigned trace_count(void) { return count; }
uint32_t trace_field(unsigned row, unsigned field) { return trace[row][field]; }
