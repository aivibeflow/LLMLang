.section .text,"ax",@progbits
.global _start
.type _start,@function
_start:
    mov $41, %eax
    ret
.size _start, .-_start

.section .rodata,"a",@progbits
.byte 1, 3, 5, 7

.section .data,"aw",@progbits
.quad 19

.section .bss,"aw",@nobits
.balign 8
.space 40
