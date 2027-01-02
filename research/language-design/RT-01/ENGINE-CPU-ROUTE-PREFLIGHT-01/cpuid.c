#include <cpuid.h>
#include <stdint.h>
#include <stdio.h>

int main(void)
{
    unsigned a, b, c, d;
    if (!__get_cpuid_count(7, 0, &a, &b, &c, &d))
        return 1;

    printf("{\"leaf7\":[%u,%u,%u,%u]", a, b, c, d);
    if (a >= 1 && __get_cpuid_count(7, 1, &a, &b, &c, &d))
        printf(",\"leaf7_1\":[%u,%u,%u,%u]", a, b, c, d);
    printf("}\n");
    return 0;
}
