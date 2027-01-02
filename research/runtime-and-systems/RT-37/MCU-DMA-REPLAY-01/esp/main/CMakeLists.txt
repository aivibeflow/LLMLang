idf_component_register(SRCS "esp32.c" "../../dma_case.c" INCLUDE_DIRS "../.."
                       REQUIRES esp_driver_spi esp_driver_gpio esp_timer)
