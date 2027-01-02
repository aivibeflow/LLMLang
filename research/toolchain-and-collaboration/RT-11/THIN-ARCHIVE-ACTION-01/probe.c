#include <stdio.h>

extern int classify_call(int);
int main(void)
{
    static const int values[] = {-53, -1, 0, 1, 61};
    for (unsigned i = 0; i < sizeof values / sizeof values[0]; ++i)
        printf("%d\n", classify_call(values[i]));
    return 0;
}
