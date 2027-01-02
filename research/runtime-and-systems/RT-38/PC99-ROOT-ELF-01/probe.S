.section .text,"ax",@progbits
.global _start, loaded
.type _start,@function
_start:
    movq root_initialized(%rip), %r12
    movq root_bss(%rip), %r13
    movq root_bss_end-8(%rip), %r14
    movabsq $0x524f4f54454c4631, %r15
loaded:
    pause
    jmp loaded
.size _start, .-_start

.section .data,"aw",@progbits
root_initialized:
    .quad 0x0123456789abcdef, 0xddeeff1020304050
    .quad 0xc6e851a2473589bd, 0x1029384756abcdef

.section .bss,"aw",@nobits
.balign 16
root_bss:
    .skip 0x2020
root_bss_end:

.section .note.GNU-stack,"",@progbits
