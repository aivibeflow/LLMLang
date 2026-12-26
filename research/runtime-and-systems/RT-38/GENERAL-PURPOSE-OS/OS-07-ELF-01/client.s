# Fixed x86-64 read client. Inherit exactly stdin, stdout and stderr.
.section .rodata
report: .asciz "report"
missing: .asciz "absent"

.section .data
out:
    .fill 20, 8, 0
bytes:
    .fill 8, 1, 0x7e
tail:
    .quad 0

.section .text
.global _start
.macro op nr, fd, ptr, count, off=0
    mov $\nr, %eax
    mov $\fd, %rdi
    mov $\ptr, %rsi
    mov $\count, %edx
    mov $\off, %r10d
    syscall
    mov %rax, (%r12)
    add $8, %r12
.endm

_start:
    lea out(%rip), %r12
    op 257, -100, missing, 0
    op 257, -100, report, 0
    op 32, 3, 0, 0
    op 0, 3, bytes, 1
    op 8, 4, 0, 1
    op 17, 4, bytes+1, 1, 2
    op 8, 3, 0, 1
    op 0, 4, bytes+2, 1
    op 8, 3, 0, 1
    op 0, 4, 0, 1
    op 8, 3, 0, 1
    op 17, 3, bytes+3, 1, 3
    op 1, 3, bytes, 1
    op 3, 3, 0, 0
    op 0, 3, bytes+4, 1
    op 0, 4, bytes+5, 1
    op 0, 4, bytes+6, 1
    op 8, 4, 0, 1
    op 3, 4, 0, 0
    op 3, 4, 0, 0

    # Append the first stdout write result, encode final write failure in exit.
    mov $1, %eax
    mov $1, %edi
    lea out(%rip), %rsi
    mov $168, %edx
    syscall
    mov %rax, tail(%rip)
    mov $1, %eax
    mov $1, %edi
    lea tail(%rip), %rsi
    mov $8, %edx
    syscall
    xor %edi, %edi
    cmp $8, %rax
    setne %dil
    mov $60, %eax
    syscall
.section .note.GNU-stack,"",@progbits
