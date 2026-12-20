.section .text
.global _start, yield_entry, yield_return, user_resume
_start:
    movabs $0x4c4c4d4c50433939, %r15
    movq $0x400ff0, %rsp
    movq $yield_id, %rdx
    movq %rsp, %rbx
yield_entry:
.if skip_syscall
    .byte 0x66, 0x90
.else
    syscall
.endif
yield_return:
    movq %rbx, %rsp
user_resume:
wait_loop:
    pause
    jmp wait_loop
