ENTRY(_start)

PHDRS
{
    code PT_LOAD FLAGS(5);
    data PT_LOAD FLAGS(6);
}

SECTIONS
{
    . = 0x400000;
    .text : { *(.text) } :code
    . = 0x402000;
    .data : { *(.data) } :data
    .bss (NOLOAD) : { *(.bss) } :data
}
