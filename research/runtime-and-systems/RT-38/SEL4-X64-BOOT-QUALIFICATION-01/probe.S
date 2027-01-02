.section .text
.global _start
_start:
    movabs $0x4c4c4d4c50433939, %r15
wait_loop:
    pause
    jmp wait_loop
