.section .text,"ax",@progbits
.global _start, fixture_write, fixture_after_write, fixture_read, probe_marker, tls_value
_start:
    leaq tls_value(%rip), %r12
fixture_write:
.if skip_fs_write
    .byte 0x0f, 0x1f, 0x44, 0x00, 0x00
.else
    wrfsbase %r12
.endif
fixture_after_write:
fixture_read:
    rdfsbase %r13
    xor %r15d, %r15d
    cmp %r12, %r13
    jne probe_marker
    movq %fs:0, %r15
probe_marker:
    pause
    jmp fixture_read

.section .rodata,"a",@progbits
.balign 8
tls_value:
    .quad 0x4653434f4e544558

.section .note.GNU-stack,"",@progbits
