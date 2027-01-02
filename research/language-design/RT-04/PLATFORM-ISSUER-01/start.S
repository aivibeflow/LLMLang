.syntax unified
.cpu cortex-m3
.thumb

.section .vectors,"a",%progbits
.word __stack_top
.word reset
.rept 12
.word halt
.endr
.word revoke_interrupt
.word halt

.section .text
.global halt
.type halt,%function
.thumb_func
halt:
    wfi
    b halt
