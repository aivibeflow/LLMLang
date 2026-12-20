#include <inttypes.h>
#include <stdio.h>
#include "driver/gpio.h"
#include "driver/spi_master.h"
#include "esp_attr.h"
#include "esp_timer.h"
#include "freertos/FreeRTOS.h"
#include "dma_case.h"

DMA_ATTR static struct dma_buffers buffers;
static spi_device_handle_t device;
static spi_transaction_t transaction;

/* Queue one full-duplex SPI transaction using the directly checked DMA buffers. */
static enum dma_status begin(struct dma_buffers *data, struct dma_observation *obs) {
    transaction = (spi_transaction_t){
        .flags = SPI_TRANS_DMA_BUFFER_ALIGN_MANUAL,
        .length = 8u * DMA_CASE_BYTES,
        .rxlength = 8u * DMA_CASE_BYTES,
        .tx_buffer = data->source,
        .rx_buffer = data->destination,
    };
    obs->start_tick = (uint32_t)esp_timer_get_time();
    esp_err_t status = spi_device_queue_trans(device, &transaction, 0);
    obs->device_status = (uint32_t)status;
    obs->pending = status == ESP_OK;
    return status == ESP_OK ? DMA_OK : DMA_DEVICE_ERROR;
}

/* Require the exact outstanding descriptor to return before allowing CPU access. */
static enum dma_status reap(struct dma_observation *obs) {
    spi_transaction_t *done = NULL;
    esp_err_t status = spi_device_get_trans_result(device, &done, pdMS_TO_TICKS(100));
    obs->end_tick = (uint32_t)esp_timer_get_time();
    obs->device_status = (uint32_t)status;
    if (status == ESP_ERR_TIMEOUT)
        return DMA_TIMEOUT;
    if (status != ESP_OK || done != &transaction)
        return DMA_DEVICE_ERROR;
    obs->pending = 0;
    return DMA_OK;
}

/* Emit an independent hex capture plus the handback and timing observations. */
static void emit(unsigned index, const struct dma_result *result) {
    printf("result=%u status=%d refused=%u handback=%u post_reuse=%u bytes=%u "
           "elapsed_ticks=%" PRIu32 " pending=%" PRIu32 " device_status=%" PRIu32 "\n",
           index, result->status, result->reuse_refused, result->handback,
           result->post_reuse_allowed, result->captured,
           result->hardware.end_tick - result->hardware.start_tick,
           result->hardware.pending, result->hardware.device_status);
    if (!result->captured)
        return;
    const uint8_t *bytes = (const uint8_t *)&result->readback;
    for (unsigned i = 0; i < sizeof result->readback; i++)
        printf("%02x", (unsigned)bytes[i]);
    puts("");
}

/* Calibrate against GPIO21, then use the dedicated wired GPIO23 to GPIO19 test loop. */
void app_main(void) {
    const spi_bus_config_t bus = {
        .mosi_io_num = GPIO_NUM_23, .miso_io_num = GPIO_NUM_19,
        .sclk_io_num = GPIO_NUM_18, .quadwp_io_num = -1, .quadhd_io_num = -1,
        .data4_io_num = -1, .data5_io_num = -1, .data6_io_num = -1, .data7_io_num = -1,
        .max_transfer_sz = DMA_CASE_BYTES,
    };
    const spi_device_interface_config_t configuration = {
        .spics_io_num = GPIO_NUM_25, .clock_speed_hz = 1000000, .queue_size = 1,
    };
    ESP_ERROR_CHECK(gpio_set_direction(GPIO_NUM_21, GPIO_MODE_OUTPUT));
    ESP_ERROR_CHECK(gpio_set_level(GPIO_NUM_21, 1));
    const int64_t start = esp_timer_get_time();
    while (esp_timer_get_time() - start < 10000) {}
    const int64_t elapsed = esp_timer_get_time() - start;
    ESP_ERROR_CHECK(gpio_set_level(GPIO_NUM_21, 0));
    printf("calibration_us=%" PRIi64 "\n", elapsed);

    ESP_ERROR_CHECK(spi_bus_initialize(SPI2_HOST, &bus, SPI_DMA_CH1));
    ESP_ERROR_CHECK(spi_bus_add_device(SPI2_HOST, &configuration, &device));
    const struct dma_adapter adapter = {begin, reap};
    for (unsigned index = 0; index < 2; index++) {
        const struct dma_result result = dma_run(&buffers, adapter, (enum dma_control)index);
        emit(index, &result);
        if (result.status != DMA_OK)
            return;
    }
    ESP_ERROR_CHECK(spi_bus_remove_device(device));
    ESP_ERROR_CHECK(spi_bus_free(SPI2_HOST));
}
