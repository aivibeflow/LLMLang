.section .text.start
.global _start, stopped
_start:
    lea stack_top(%rip), %rsp
    call root_main
stopped:
    pause
    jmp stopped
.section .bss
.balign 16
    .skip 8192
stack_top:
.section .note.GNU-stack,"",@progbits
