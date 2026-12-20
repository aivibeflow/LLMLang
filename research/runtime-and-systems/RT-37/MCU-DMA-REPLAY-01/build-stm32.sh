#!/bin/sh
# Build a board image with the same startup, linker layout and ABI as the target manifest.
set -eu
if [ "$#" -ne 3 ]; then
    echo "usage: $0 f1|f4 vendor-source-cache output-directory" >&2
    exit 2
fi
profile=$1
sdk=$(realpath "$2")
mkdir -p "$3"
out=$(realpath "$3")
fixture=$(cd "$(dirname "$0")" && pwd)
cc=${ARM_NONE_EABI_GCC:-arm-none-eabi-gcc}
case $profile in
    f1)
        device_revision=8a76309ed1250d817e9c888c4417171d2ba3ba63
        layout_hash=d989c47e0e1db102224a64f608654c508f4888debbfc980863e34a90a6643ebe
        startup_hash=2383dc2f6becf92725d0898b37a08ee00aa3e05d27f9fdfdf778e5cae9edc977
        set -- -mcpu=cortex-m3 -mfloat-abi=soft -DSTM32F103xB
        ;;
    f4)
        device_revision=3c77349ce04c8af401454cc51f85ea9a50e34fc1
        layout_hash=53c288fabad63c3e4b5b7c7402d9b06f6c5af175f7d38b319f631922daf00c5e
        startup_hash=7312b3fa37e0f749e1122b9bbf50de71e1bab533394280647404b96807058903
        set -- -mcpu=cortex-m4 -mfloat-abi=hard -mfpu=fpv4-sp-d16 -DSTM32F407xx
        ;;
    *) exit 2 ;;
esac
device=$sdk/stm32-$profile/device
common=$sdk/stm32-$profile/common/Drivers/CMSIS/Include
test "$(git -C "$device" rev-parse HEAD)" = "$device_revision"
test -z "$(git -C "$device" status --porcelain)"
printf '%s  %s\n%s  %s\n' "$startup_hash" "$sdk/$profile-startup.s" "$layout_hash" "$sdk/$profile-layout.ld" |
    sha256sum -c -
"$cc" --version > "$out/gcc-version.txt"
"$cc" "$@" -std=c11 -mthumb -g -Os -ffreestanding -ffunction-sections -fdata-sections \
    -I "$device/Include" -I "$common" -nostartfiles --specs=nosys.specs \
    -Wl,--gc-sections,-T,"$sdk/$profile-layout.ld",-Map,"$out/dma.map" \
    "$sdk/$profile-startup.s" "$device/Source/Templates/system_stm32${profile}xx.c" \
    "$fixture/stm32.c" "$fixture/dma_case.c" -o "$out/dma.elf"
sha256sum "$out/dma.elf"
