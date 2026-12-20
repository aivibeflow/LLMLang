ENTRY(_start)

PHDRS { code PT_LOAD FLAGS(5); }

SECTIONS
{
    . = 0x400000;
    .text : { *(.text) *(.rodata) } :code
}
