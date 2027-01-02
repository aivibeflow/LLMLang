.section .text.start,"ax",@progbits
.global _start, setup_failed, before_affinity, after_affinity, child_entry, child_loop, child_continue
_start:
    leaq root_stack_top(%rip), %rsp
    call root_main
root_idle:
    pause
    jmp root_idle

setup_failed:
    pause
    jmp setup_failed

before_affinity:
    ret
after_affinity:
    ret

child_entry:
    movabsq $0x534d50535553504e, %r15
    movq $1, child_ready(%rip)
child_loop:
    cmpq $0, child_go(%rip)
    jne child_continue
    pause
    jmp child_loop
child_continue:
    pause
    jmp child_continue

.section .rodata,"a",@progbits
.global destination_core
destination_core:
    .quad requested_cpu

.section .bss,"aw",@nobits
.balign 16
root_stack:
    .skip 4096
root_stack_top:
child_stack:
    .skip 4096
.global child_stack_top
child_stack_top:

.section .note.GNU-stack,"",@progbits
