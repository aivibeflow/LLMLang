#ifndef DMA_CASE_H
#define DMA_CASE_H

#include <stdint.h>

enum { DMA_CASE_BYTES = 32, DMA_CASE_GUARD = 4 };
enum dma_status { DMA_OK, DMA_TIMEOUT, DMA_DEVICE_ERROR, DMA_BAD_READBACK };
enum dma_control { DMA_NORMAL, DMA_PREMATURE_REUSE };

struct dma_buffers {
    _Alignas(4) uint8_t source[DMA_CASE_BYTES];
    uint8_t guard_before[DMA_CASE_GUARD];
    _Alignas(4) uint8_t destination[DMA_CASE_BYTES];
    uint8_t guard_after[DMA_CASE_GUARD];
};

struct dma_observation {
    uint32_t start_tick;
    uint32_t end_tick;
    uint32_t pending;
    uint32_t device_status;
};

struct dma_result {
    enum dma_status status;
    unsigned reuse_refused;
    unsigned handback;
    unsigned post_reuse_allowed;
    unsigned captured;
    struct dma_observation hardware;
    struct dma_buffers readback;
};

struct dma_adapter {
    enum dma_status (*begin)(struct dma_buffers *, struct dma_observation *);
    enum dma_status (*reap)(struct dma_observation *);
};

struct dma_result dma_run(struct dma_buffers *, struct dma_adapter, enum dma_control);
#endif
