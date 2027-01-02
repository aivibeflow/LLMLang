#include <sel4/sel4.h>

extern void report_priority(seL4_Word request, seL4_Word error, seL4_Word minimum, seL4_Word maximum);
extern void stop_fixture(void) __attribute__((noreturn));

void __assert_fail(const char *expr, const char *file, int line, const char *fn)
{
    (void)expr;
    (void)file;
    (void)line;
    (void)fn;
    stop_fixture();
}

void root_main(seL4_BootInfo *info)
{
    seL4_SetIPCBuffer(info->ipcBuffer);
    const seL4_Word cases[] = {250, 256, 255};
    for (unsigned i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) {
        seL4_Error error = seL4_TCB_SetPriority(seL4_CapInitThreadTCB, seL4_CapInitThreadTCB, cases[i]);
        seL4_Word minimum = error == seL4_RangeError ? seL4_GetMR(0) : 0;
        seL4_Word maximum = error == seL4_RangeError ? seL4_GetMR(1) : 0;
        report_priority(cases[i], error, minimum, maximum);
    }
    stop_fixture();
}
