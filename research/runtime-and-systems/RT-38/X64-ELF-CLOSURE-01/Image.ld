OUTPUT_FORMAT(elf64-x86-64)
ENTRY(_start)

PHDRS
{
  code PT_LOAD FLAGS(5);
  data PT_LOAD FLAGS(6);
}

VIRTUAL = 0xffffffff80000000;
PHYSICAL = 0x00100000;

SECTIONS
{
  . = VIRTUAL;
  .text : AT(PHYSICAL) { *(.text) } :code
  .rodata : AT(ADDR(.rodata) - VIRTUAL + PHYSICAL) { *(.rodata) } :code
  . = ALIGN(4096);
  .data : AT(ADDR(.data) - VIRTUAL + PHYSICAL) { *(.data) } :data
  .bss (NOLOAD) : AT(ADDR(.bss) - VIRTUAL + PHYSICAL) { *(.bss) } :data
  .unexpected : { *(.rela*) *(.got*) *(.iplt*) *(.igot*) } :NONE
  ASSERT(SIZEOF(.unexpected) == 0, "dynamic-linkage or relocation residue")
  /DISCARD/ : { *(.note.GNU-stack) *(.comment) }
}
