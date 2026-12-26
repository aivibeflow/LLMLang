// Firmware fixture for grant issuance and one interrupt-driven authority update.
#include <stdint.h>

enum policy { possession, recheck, serialized };
enum scenario {
    unchanged, ancestor_before_check, ancestor_after_check, unrelated_after_check,
    ancestor_after_effect, invalid_issuer, excessive_scope, child_after_check, reissue_before_check
};
enum update { no_update, revoke_ancestor, revoke_child, reissue_ancestor, revoke_unrelated };

static volatile uint32_t ancestor;
static volatile uint32_t child;
static volatile uint32_t pending;

static void uart(char value) {
    volatile uint32_t *const reg = (volatile uint32_t *)0x4000c000;
    while (reg[0x18 / 4] & 0x20) {}
    reg[0] = (uint32_t)value;
}

static void irq_mask(void) {
    __asm volatile("cpsid i" ::: "memory");
}

static void irq_unmask(void) {
    __asm volatile("cpsie i; dsb; isb" ::: "memory");
}

void revoke_interrupt(void) {
    uint32_t request = pending;
    // Low bit is the active flag. Higher bits encode the revision.
    if (request == revoke_ancestor) ancestor = (ancestor + 2u) & ~1u;
    if (request == reissue_ancestor) ancestor = (ancestor + 2u) | 1u;
    if (request == revoke_child) child = (child + 2u) & ~1u;
    uart(request == revoke_unrelated ? 'u' : 'r');
    pending = no_update;
}

static void pend(enum update request) {
    pending = request;
    *(volatile uint32_t *)0xe000ed04 = 1u << 28; // ICSR.PENDSVSET
    __asm volatile("dsb; isb" ::: "memory");
}

static void trial(enum policy route, enum scenario selected) {
    ancestor = 3;
    child = 3;
    const uint32_t trusted_issuer = 1;
    uint32_t issuer_id = selected == invalid_issuer ? 2 : trusted_issuer;
    uint32_t ancestor_scope = 3, holder_scope = 1;
    uint32_t request_scope = selected == excessive_scope ? 2 : 1;
    if (issuer_id != trusted_issuer || (request_scope & ~(holder_scope & ancestor_scope))) {
        uart('D');
        return;
    }
    uint32_t issued_ancestor = ancestor;
    uint32_t issued_child = child;
    if (selected == ancestor_before_check) pend(revoke_ancestor);
    if (selected == reissue_before_check) pend(reissue_ancestor);

    if (route == serialized) irq_mask();
    int admitted = route == possession || (ancestor == issued_ancestor && child == issued_child);
    if (selected == ancestor_after_check) pend(revoke_ancestor);
    if (selected == child_after_check) pend(revoke_child);
    if (selected == unrelated_after_check) pend(revoke_unrelated);
    uart(admitted ? 'E' : 'D');
    if (route == serialized) irq_unmask();
    if (selected == ancestor_after_effect) pend(revoke_ancestor);
}

void reset(void) {
    volatile uint32_t *const reg = (volatile uint32_t *)0x4000c000;
    reg[0x2c / 4] = 0x60;
    reg[0x30 / 4] = 0x0101;
    pending = no_update;
    irq_unmask();
    for (enum policy route = possession; route <= serialized; ++route) {
        for (enum scenario selected = unchanged; selected <= reissue_before_check; ++selected) {
            trial(route, selected);
            uart(' ');
        }
    }
    uart('!');
    for (;;) __asm volatile("wfi");
}
