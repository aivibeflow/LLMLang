#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "dma_case.h"

enum scenario { COMPLETE, SHORT, GUARD_CHANGE, TIMEOUT, ERROR, SOURCE_CHANGE, START_ERROR };
static enum scenario scenario;
static struct dma_buffers *active;
static unsigned begin_calls;
static unsigned reap_calls;
static unsigned transfer_bytes;
static unsigned transfer_units;

/* Stage a hosted transfer without exposing its buffer to the CPU coordinator. */
static enum dma_status begin(struct dma_buffers *buffers, struct dma_observation *obs) {
    ++begin_calls;
    active = buffers;
    obs->start_tick = 50;
    obs->pending = transfer_units;
    return scenario == START_ERROR ? DMA_DEVICE_ERROR : DMA_OK;
}

/* Supply deterministic normal, short, corrupt or incomplete adapter outcomes. */
static enum dma_status reap(struct dma_observation *obs) {
    ++reap_calls;
    obs->end_tick = 54;
    if (scenario == TIMEOUT)
        return DMA_TIMEOUT;
    if (scenario == ERROR)
        return DMA_DEVICE_ERROR;
    memcpy(active->destination, active->source,
           scenario == SHORT ? transfer_bytes - 1u : transfer_bytes);
    if (scenario == GUARD_CHANGE)
        active->guard_after[0] = 0;
    if (scenario == SOURCE_CHANGE)
        active->source[3] ^= 0x80;
    obs->pending = 0;
    return DMA_OK;
}

/* Emit one stable receipt line using the shared coordinator entry point. */
int main(int argc, char *argv[]) {
    if (argc != 5)
        return 2;
    const char *unit = argv[1];
    transfer_units = (unsigned)atoi(argv[2]);
    if (strcmp(unit, "word") == 0 && transfer_units <= DMA_CASE_BYTES / 4u)
        transfer_bytes = transfer_units * 4u;
    else if (strcmp(unit, "bit") == 0 && transfer_units <= 8u * DMA_CASE_BYTES
             && transfer_units % 8u == 0)
        transfer_bytes = transfer_units / 8u;
    if (!transfer_bytes)
        return 2;
    scenario = (enum scenario)atoi(argv[3]);
    enum dma_control control = (enum dma_control)atoi(argv[4]);
    struct dma_buffers buffers;
    const struct dma_adapter adapter = {begin, reap};
    struct dma_result result = dma_run(&buffers, adapter, control);
    printf("%u %u %u %u %u %u %u %u ", (unsigned)result.status,
           result.reuse_refused, result.handback, result.post_reuse_allowed,
           result.captured, begin_calls, reap_calls, result.hardware.pending);
    const unsigned char *bytes = (const unsigned char *)&result.readback;
    if (result.captured) {
        for (unsigned i = 0; i < sizeof result.readback; i++)
            printf("%02x", (unsigned)bytes[i]);
    } else {
        printf("-");
    }
    puts("");
    return 0;
}
