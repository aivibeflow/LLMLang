#include <sel4/sel4.h>

extern void before_first(void);
extern void after_first(void);
extern void before_second(void);
extern void after_second(void);
extern void setup_failed(void) __attribute__((noreturn));
extern void child_entry(void);
extern unsigned char child_stack_top[];
extern const seL4_Word suspend_enabled;
volatile seL4_Word child_beat;
volatile seL4_Word resume_baseline;

volatile seL4_Word probe_stage;
volatile seL4_Word probe_status[9];
volatile seL4_Word ram_untypeds;
volatile seL4_Word tcb_sized_ram_untypeds;
volatile unsigned probe_assertion_line;

void __assert_fail(const char *expression, const char *file, int line, const char *function)
{
    (void)expression;
    (void)file;
    (void)function;
    probe_assertion_line = line;
    setup_failed();
}

static void checked(unsigned step, seL4_Error result)
{
    probe_status[step] = result;
    probe_stage = step + 1;
    if (result != seL4_NoError) {
        setup_failed();
    }
}

void root_main(seL4_BootInfo *info)
{
    seL4_SetIPCBuffer(info->ipcBuffer);
    seL4_CPtr chosen = info->untyped.end;
    for (seL4_CPtr slot = info->untyped.start; slot < info->untyped.end; ++slot) {
        const seL4_UntypedDesc *descriptor = &info->untypedList[slot - info->untyped.start];
        if (!descriptor->isDevice) {
            ++ram_untypeds;
            if (descriptor->sizeBits >= seL4_TCBBits) {
                ++tcb_sized_ram_untypeds;
                if (chosen == info->untyped.end) {
                    chosen = slot;
                }
            }
        }
    }
    if (chosen == info->untyped.end || info->empty.start == info->empty.end) {
        setup_failed();
    }

    seL4_CPtr child = info->empty.start;
    checked(0, seL4_Untyped_Retype(chosen, seL4_TCBObject, 0, seL4_CapInitThreadCNode, 0, 0, child, 1));
    seL4_Word guard = seL4_CNode_CapData_new(0, seL4_WordBits - info->initThreadCNodeSizeBits).words[0];
    checked(1, seL4_TCB_Configure(child, seL4_CapNull, seL4_CapInitThreadCNode, guard,
                                seL4_CapInitThreadVSpace, 0, 0, seL4_CapInitThreadIPCBuffer));
    seL4_UserContext registers = {0};
    registers.rip = (seL4_Word)child_entry;
    registers.rsp = (seL4_Word)child_stack_top;
    registers.rflags = 0x202;
    checked(2, seL4_TCB_WriteRegisters(child, 0, 0, sizeof(registers) / sizeof(seL4_Word), &registers));
    checked(3, seL4_TCB_SetPriority(child, seL4_CapInitThreadTCB, seL4_MaxPrio - 1));
    checked(4, seL4_TCB_SetAffinity(child, 1));
    checked(5, seL4_TCB_Resume(child));
    while (!child_beat) {
        __asm__ volatile("pause");
    }
    before_first();
    checked(6, seL4_TCB_Suspend(child));
    after_first();

    resume_baseline = child_beat;
    checked(7, seL4_TCB_Resume(child));
    while (child_beat == resume_baseline) {
        __asm__ volatile("pause");
    }
    before_second();
    if (suspend_enabled) {
        checked(8, seL4_TCB_Suspend(child));
    }
    after_second();
}
