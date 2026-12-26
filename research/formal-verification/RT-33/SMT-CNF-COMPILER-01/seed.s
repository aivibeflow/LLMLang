# Retained CNF (x or y) and (x or not y)
.text
mov $1, %eax
xor %ecx, %ecx
mov %edi, %edx
or %edx, %ecx
mov %esi, %edx
or %edx, %ecx
and %ecx, %eax
xor %ecx, %ecx
mov %edi, %edx
or %edx, %ecx
mov %esi, %edx
xor $1, %edx
or %edx, %ecx
and %ecx, %eax
ret
