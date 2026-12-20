.section .text.start
.global _start, setup_failed, setup_complete
_start:
    lea root_stack_top(%rip), %rsp
    call root_main
setup_failed:
    pause
    jmp setup_failed
setup_complete:
    pause
    jmp setup_complete

.section .text
.global root_boundary, root_yield, root_return
root_boundary:
    pushq %rbx
    movq %rsp, %rbx
    movq %rdi, %rdx
root_yield:
.if skip_root_yield
    .byte 0x66, 0x90
.else
    syscall
.endif
root_return:
    movq %rbx, %rsp
    popq %rbx
    ret

.global child_entry, child_yield
child_entry:
    movabs $0x4348494c44593139, %r15
    movq %rsp, %rbx
    movq $yield_id, %rdx
child_yield:
    syscall
    movq %rbx, %rsp
child_stop:
    pause
    jmp child_stop

.section .bss
.balign 16
root_stack:
    .skip 4096
root_stack_top:
child_stack:
    .skip 4096
.global child_stack_top
child_stack_top:
.section .note.GNU-stack,"",@progbits
