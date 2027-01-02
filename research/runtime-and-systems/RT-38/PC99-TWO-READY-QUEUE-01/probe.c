#include <sel4/sel4.h>

extern void child_entry(void);
extern void root_boundary(seL4_Word number);
extern void setup_failed(void) __attribute__((noreturn));
extern void setup_complete(void) __attribute__((noreturn));
extern unsigned char child_stack_top[];

volatile seL4_Word probe_stage;
volatile seL4_Word probe_status[5];
volatile seL4_Word child_cap;
volatile seL4_Word ram_untypeds;
volatile seL4_Word tcb_sized_ram_untypeds;

const seL4_Word bootinfo_layout[] = {
    __builtin_offsetof(seL4_BootInfo, empty),
    __builtin_offsetof(seL4_BootInfo, untyped),
    __builtin_offsetof(seL4_BootInfo, untypedList),
    sizeof(seL4_UntypedDesc),
    __builtin_offsetof(seL4_UntypedDesc, sizeBits),
    __builtin_offsetof(seL4_UntypedDesc, isDevice),
    seL4_TCBBits,
    CONFIG_MAX_NUM_BOOTINFO_UNTYPED_CAPS,
};

volatile unsigned probe_assertion_line;

/* Preserve libsel4's assertions and expose a failure before the experiment proceeds. */
void __assert_fail(const char *expression, const char *file, int line, const char *function)
{
    (void)expression;
    (void)file;
    (void)function;
    probe_assertion_line = line;
    setup_failed();
}

/* Record each normal setup result before deciding whether to enter the test. */
static void checked(unsigned stage, seL4_Error status)
{
    probe_status[stage] = status;
    probe_stage = stage + 1;
    if (status != seL4_NoError) {
        setup_failed();
    }
}

/* Use the initial task's ordinary capabilities to create one sibling in the same VSpace. */
void root_main(seL4_BootInfo *info)
{
    seL4_SetIPCBuffer(info->ipcBuffer);
    seL4_CPtr untyped = info->untyped.end;
    for (seL4_CPtr slot = info->untyped.start; slot < info->untyped.end; ++slot) {
        seL4_UntypedDesc *descriptor = &info->untypedList[slot - info->untyped.start];
        if (!descriptor->isDevice) {
            ++ram_untypeds;
            if (descriptor->sizeBits >= seL4_TCBBits) {
                ++tcb_sized_ram_untypeds;
                if (untyped == info->untyped.end) {
                    untyped = slot;
                }
            }
        }
    }
    if (untyped == info->untyped.end || info->empty.start == info->empty.end) {
        setup_failed();
    }

    seL4_CPtr child = info->empty.start;
    child_cap = child;
    checked(0, seL4_Untyped_Retype(untyped, seL4_TCBObject, 0, seL4_CapInitThreadCNode,
                                 0, 0, child, 1));
    seL4_Word guard = seL4_CNode_CapData_new(0, seL4_WordBits - info->initThreadCNodeSizeBits).words[0];
    checked(1, seL4_TCB_Configure(child, seL4_CapNull, seL4_CapInitThreadCNode, guard,
                                seL4_CapInitThreadVSpace, 0, 0, seL4_CapInitThreadIPCBuffer));
    seL4_UserContext registers = {0};
    registers.rip = (seL4_Word)child_entry;
    registers.rsp = (seL4_Word)child_stack_top;
    registers.rflags = 0x202;
    checked(2, seL4_TCB_WriteRegisters(child, 0, 0, sizeof(registers) / sizeof(seL4_Word), &registers));
    checked(3, seL4_TCB_SetPriority(child, seL4_CapInitThreadTCB, seL4_MaxPrio));
    checked(4, seL4_TCB_Resume(child));

    root_boundary(seL4_SysYield);
    setup_complete();
}
