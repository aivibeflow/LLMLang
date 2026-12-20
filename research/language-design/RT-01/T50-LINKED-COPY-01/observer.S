.text
.globl monitored_call
.type monitored_call, @function
monitored_call:
    push %rbx
    push %rbp
    push %r12
    push %r13
    push %r14
    push %r15
    sub $8, %rsp
    mov $31, %rbx
    mov $37, %rbp
    mov $41, %r12
    mov $43, %r13
    mov $47, %r14
    mov $53, %r15
    cld
    mov %rcx, %rax
    int3
    call *%rax
    int3
    add $8, %rsp
    pop %r15
    pop %r14
    pop %r13
    pop %r12
    pop %rbp
    pop %rbx
    ret
.size monitored_call, .-monitored_call
.section .note.GNU-stack,"",@progbits
