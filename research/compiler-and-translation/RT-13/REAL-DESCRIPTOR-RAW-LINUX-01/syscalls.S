/* Minimal Linux entry and system-call adapters for the two target C ABIs. */
.text
.globl _start
.type _start, %function
_start:
#if defined(__x86_64__)
    mov (%rsp), %rdi
    lea 8(%rsp), %rsi
    and $-16, %rsp
    call exercise
    mov %eax, %edi
    mov $60, %eax
    syscall
#elif defined(__aarch64__)
    ldr x0, [sp]
    add x1, sp, #8
    bl exercise
    mov x8, #93
    svc #0
#else
#error unsupported target
#endif
.size _start, .-_start

.macro raw_call name, number
    .globl \name
    .type \name, %function
\name:
#if defined(__x86_64__)
    mov $\number, %eax
    syscall
#elif defined(__aarch64__)
    mov x8, #\number
    svc #0
#endif
    ret
    .size \name, .-\name
.endm

#if defined(__x86_64__)
.globl raw_openat
.type raw_openat, %function
raw_openat:
    mov %rcx, %r10
    mov $257, %eax
    syscall
    ret
.size raw_openat, .-raw_openat

raw_call raw_write, 1
raw_call raw_close, 3
raw_call raw_fcntl, 72
#elif defined(__aarch64__)
raw_call raw_openat, 56
raw_call raw_write, 64
raw_call raw_close, 57
raw_call raw_fcntl, 25
#endif

.section .note.GNU-stack,""
