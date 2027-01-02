.section .text.start,"ax",@progbits
.global _start, setup_failed, before_first, after_first, before_second, after_second
.global child_entry, child_loop, child_pause, child_next
_start:
    leaq root_stack_top(%rip), %rsp
    call root_main
root_idle:
    pause
    jmp root_idle

setup_failed:
    pause
    jmp setup_failed

before_first:
    ret
after_first:
    ret
before_second:
    ret
after_second:
    ret

child_entry:
    movabsq $0x534d50535553504e, %r15
child_loop:
    incq child_beat(%rip)
child_pause:
    pause
child_next:
    jmp child_loop

.section .rodata,"a",@progbits
.global suspend_enabled
suspend_enabled:
    .quad requested_suspend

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
