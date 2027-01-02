.section .text.start
.global _start
_start:
    lea root_stack_top(%rip), %rsp
    call root_main
.global stop_fixture
stop_fixture:
    pause
    jmp stop_fixture

.section .text
.global report_priority
report_priority:
    ret

.section .bss
.balign 16
root_stack:
    .skip 4096
root_stack_top:
