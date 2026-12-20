.section .text.start,"ax",@progbits
.global _start, setup_failed, before_resume, after_resume, child_entry, child_marker
_start:
    leaq root_stack_top(%rip), %rsp
    call root_main
root_idle:
    pause
    jmp root_idle

setup_failed:
    pause
    jmp setup_failed

before_resume:
    ret
after_resume:
    ret

child_entry:
    movabsq $0x534d50524553554d, %r15
child_marker:
    nop
child_idle:
    pause
    jmp child_idle

.section .rodata,"a",@progbits
.global target_cpu
target_cpu:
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
