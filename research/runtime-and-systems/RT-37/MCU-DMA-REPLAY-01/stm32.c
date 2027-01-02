#include "dma_case.h"

#if defined(STM32F103xB)
#include "stm32f1xx.h"
#define UNIT DMA1_Channel1
#define CONTROL CCR
#define ENABLE DMA_CCR_EN
#define COUNT CNDTR
#define STATUS DMA1->ISR
#define COMPLETE DMA_ISR_TCIF1
#define ERROR_BITS DMA_ISR_TEIF1
#define CLEAR() (DMA1->IFCR = DMA_IFCR_CGIF1)
#define SRAM_LIMIT 0x20005000u
#define DISABLE_DMA() (UNIT->CCR &= ~ENABLE)
#elif defined(STM32F407xx)
#include "stm32f4xx.h"
#define UNIT DMA2_Stream0
#define CONTROL CR
#define ENABLE DMA_SxCR_EN
#define COUNT NDTR
#define STATUS DMA2->LISR
#define COMPLETE DMA_LISR_TCIF0
#define ERROR_BITS (DMA_LISR_TEIF0 | DMA_LISR_DMEIF0 | DMA_LISR_FEIF0)
#define CLEAR() (DMA2->LIFCR = DMA_LIFCR_CTCIF0 | DMA_LIFCR_CHTIF0 | DMA_LIFCR_CTEIF0 \
                               | DMA_LIFCR_CDMEIF0 | DMA_LIFCR_CFEIF0)
#define SRAM_LIMIT 0x20020000u
#define DISABLE_DMA() (UNIT->CR &= ~ENABLE)
#else
#error "Select the exact STM32F103xB or STM32F407xx device"
#endif

static struct dma_buffers buffers;
volatile struct dma_result dma_board_result[2];
volatile uint32_t dma_board_done;
volatile uint32_t dma_board_count;
volatile uint32_t dma_core_clock_hz;
volatile uint32_t dma_calibration_ticks;

/* Provide the startup assembly's empty C constructor hook for this bare-metal app. */
void __libc_init_array(void) {}

/* Configure a bounded DWT clock and the board's calibration LED pin. */
static void calibrate(void) {
    SystemCoreClockUpdate();
    dma_core_clock_hz = SystemCoreClock;
    CoreDebug->DEMCR |= CoreDebug_DEMCR_TRCENA_Msk;
    DWT->CYCCNT = 0;
    DWT->CTRL |= DWT_CTRL_CYCCNTENA_Msk;
#if defined(STM32F103xB)
    RCC->APB2ENR |= RCC_APB2ENR_IOPAEN;
    (void)RCC->APB2ENR;
    GPIOA->CRL = (GPIOA->CRL & ~(0xfu << 20)) | (2u << 20);
    GPIOA->BSRR = 1u << 5;
#else
    RCC->AHB1ENR |= RCC_AHB1ENR_GPIODEN;
    (void)RCC->AHB1ENR;
    GPIOD->MODER = (GPIOD->MODER & ~(3u << 24)) | (1u << 24);
    GPIOD->BSRR = 1u << 12;
#endif
    const uint32_t start = DWT->CYCCNT;
    for (uint32_t polls = SystemCoreClock / 10u; polls; polls--) {
        if (DWT->CYCCNT - start >= SystemCoreClock / 100u)
            break;
    }
    dma_calibration_ticks = DWT->CYCCNT - start;
#if defined(STM32F103xB)
    GPIOA->BSRR = 1u << 21;
#else
    GPIOD->BSRR = 1u << 28;
#endif
}

/* Program an exclusive, normal-mode, word-width SRAM transfer. */
static enum dma_status begin(struct dma_buffers *data, struct dma_observation *obs) {
    if ((uintptr_t)data < 0x20000000u || (uintptr_t)data > SRAM_LIMIT - sizeof *data
        || dma_calibration_ticks < dma_core_clock_hz / 100u)
        return DMA_DEVICE_ERROR;
#if defined(STM32F103xB)
    RCC->AHBENR |= RCC_AHBENR_DMA1EN;
    (void)RCC->AHBENR;
#else
    RCC->AHB1ENR |= RCC_AHB1ENR_DMA2EN;
    (void)RCC->AHB1ENR;
#endif
    if (UNIT->CONTROL & ENABLE)
        return DMA_DEVICE_ERROR;
    CLEAR();
    UNIT->COUNT = DMA_CASE_BYTES / 4u;
#if defined(STM32F103xB)
    UNIT->CPAR = (uint32_t)(uintptr_t)data->source;
    UNIT->CMAR = (uint32_t)(uintptr_t)data->destination;
    UNIT->CCR = DMA_CCR_MEM2MEM | DMA_CCR_PINC | DMA_CCR_MINC | DMA_CCR_PSIZE_1
                | DMA_CCR_MSIZE_1;
#else
    UNIT->PAR = (uint32_t)(uintptr_t)data->source;
    UNIT->M0AR = (uint32_t)(uintptr_t)data->destination;
    UNIT->FCR = DMA_SxFCR_DMDIS;
    UNIT->CR = DMA_SxCR_DIR_1 | DMA_SxCR_PINC | DMA_SxCR_MINC | DMA_SxCR_PSIZE_1
               | DMA_SxCR_MSIZE_1;
#endif
    __DMB();
    obs->start_tick = DWT->CYCCNT;
    UNIT->CONTROL |= ENABLE;
    return DMA_OK;
}

/* Hand back the buffer only after full completion, disable confirmation and a barrier. */
static enum dma_status reap(struct dma_observation *obs) {
    const uint32_t limit = dma_core_clock_hz / 10u;
    for (uint32_t polls = limit; polls; polls--) {
        const uint32_t flags = STATUS;
        obs->end_tick = DWT->CYCCNT;
        obs->pending = UNIT->COUNT;
        obs->device_status = flags;
        if (flags & ERROR_BITS)
            return DMA_DEVICE_ERROR;
        if (obs->end_tick - obs->start_tick >= limit)
            break;
        if ((flags & COMPLETE) && obs->pending == 0) {
            DISABLE_DMA();
            if ((UNIT->CONTROL & ENABLE) == 0) {
                CLEAR();
                __DMB();
                return DMA_OK;
            }
        }
    }
    return DMA_TIMEOUT;
}

/* Publish bounded plain data for SWD readout after the adapter releases its buffers. */
int main(void) {
    const struct dma_adapter adapter = {begin, reap};
    calibrate();
    dma_board_result[0] = dma_run(&buffers, adapter, DMA_NORMAL);
    dma_board_count = 1;
    if (dma_board_result[0].status == DMA_OK) {
        dma_board_result[1] = dma_run(&buffers, adapter, DMA_PREMATURE_REUSE);
        dma_board_count = 2;
    }
    dma_board_done = 1;
    for (;;)
        __WFI();
}
