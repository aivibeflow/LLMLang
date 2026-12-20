#include "slot.h"

_Static_assert(sizeof(word) == 4, "the fixture requires u32");
_Static_assert(sizeof(struct slot) == 8 && _Alignof(struct slot) >= 4,
               "the slot requires two aligned u32 words");
_Static_assert(__atomic_always_lock_free(4, 0), "no lock-backed fixture fallback");

/* Reset only while both actors are idle. */
void reset(struct slot *slot) {
    __atomic_store_n(&slot->payload, 0, __ATOMIC_RELAXED);
    __atomic_store_n(&slot->flag, 0, __ATOMIC_RELAXED);
}

/* Stage one payload and publish its token to the consumer. */
word put(struct slot *slot, word token, word payload, word publish) {
    if (token == 0 || token > SLOT_MAX || payload > SLOT_MAX) {
        return SLOT_INVALID;
    }
    if (__atomic_load_n(&slot->flag, __ATOMIC_ACQUIRE) != 0) {
        return SLOT_BUSY;
    }
    __atomic_store_n(&slot->payload, payload, __ATOMIC_RELAXED);
    if (publish == 0) {
        return SLOT_STAGED;
    }
    __atomic_store_n(&slot->flag, token, __ATOMIC_RELEASE);
    return SLOT_OK;
}

/* Consume only the explicitly requested token, reserving the slot during the read. */
word take(struct slot *slot, word token) {
    if (token == 0 || token > SLOT_MAX) {
        return SLOT_INVALID;
    }
    word seen = __atomic_load_n(&slot->flag, __ATOMIC_ACQUIRE);
    if (seen == 0) {
        return SLOT_EMPTY;
    }
    if (seen != token) {
        return SLOT_WRONG_TOKEN;
    }
    if (!__atomic_compare_exchange_n(&slot->flag, &seen, SLOT_CLAIMED, 0,
                                     __ATOMIC_ACQ_REL, __ATOMIC_ACQUIRE)) {
        return SLOT_RETRY;
    }
    word delivered = __atomic_load_n(&slot->payload, __ATOMIC_RELAXED);
    __atomic_store_n(&slot->flag, 0, __ATOMIC_RELEASE);
    return SLOT_OK | delivered;
}
