#include "dma_case.h"

/* Claim the only fixture buffer before any caller can modify it. */
static int claim(unsigned *owned) {
    if (*owned)
        return 0;
    *owned = 1;
    return 1;
}

/* Exercise handback through the same coordinator on the host and each board. */
struct dma_result dma_run(struct dma_buffers *buffers, struct dma_adapter adapter,
                          enum dma_control control) {
    struct dma_result result = {0};
    unsigned owned = 0;
    claim(&owned);
    for (unsigned i = 0; i < DMA_CASE_BYTES; i++) {
        buffers->source[i] = (uint8_t)(i * 73u + 41u);
        buffers->destination[i] = 0xcc;
    }
    for (unsigned i = 0; i < DMA_CASE_GUARD; i++) {
        buffers->guard_before[i] = 0xd3;
        buffers->guard_after[i] = 0x5a;
    }

    result.status = adapter.begin(buffers, &result.hardware);
    if (result.status == DMA_OK && control == DMA_PREMATURE_REUSE) {
        result.reuse_refused = !claim(&owned);
        if (!result.reuse_refused)
            buffers->source[0] = 0;
    }
    if (result.status == DMA_OK)
        result.status = adapter.reap(&result.hardware);
    if (result.status != DMA_OK)
        return result;

    owned = 0;
    result.handback = 1;
    result.captured = DMA_CASE_BYTES;
    result.readback = *buffers;
    for (unsigned i = 0; i < DMA_CASE_BYTES; i++) {
        if (buffers->source[i] != (uint8_t)(i * 73u + 41u)
            || buffers->destination[i] != buffers->source[i])
            result.status = DMA_BAD_READBACK;
    }
    for (unsigned i = 0; i < DMA_CASE_GUARD; i++) {
        if (buffers->guard_before[i] != 0xd3 || buffers->guard_after[i] != 0x5a)
            result.status = DMA_BAD_READBACK;
    }
    result.post_reuse_allowed = claim(&owned);
    return result;
}
