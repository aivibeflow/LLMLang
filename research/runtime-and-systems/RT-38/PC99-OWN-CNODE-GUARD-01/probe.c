#include <sel4/sel4.h>

enum operation {
    MINT_ALIAS,
    COPY_MATCHING,
    COPY_MISMATCHING,
    COPY_RETRY
};

struct observation {
    seL4_Word operation;
    seL4_Word radix;
    seL4_Word alias_slot;
    seL4_Word source_root;
    seL4_Word source_path;
    seL4_Word destination;
    seL4_Word status;
    seL4_Word fault[5];
};

extern void start_guard_fixture(void);
extern void report_guard(const struct observation *result);
extern void stop_fixture(void) __attribute__((noreturn));

void __assert_fail(const char *expression, const char *file, int line, const char *function)
{
    (void)expression;
    (void)file;
    (void)line;
    (void)function;
    stop_fixture();
}

static void record_result(struct observation *result, seL4_Error error)
{
    result->status = error;
    for (unsigned i = 0; i < 5; i++) {
        result->fault[i] = error == seL4_FailedLookup ? seL4_GetMR(i) : 0;
    }
    report_guard(result);
}

void root_main(seL4_BootInfo *info)
{
    seL4_SetIPCBuffer(info->ipcBuffer);
    seL4_Word radix = info->initThreadCNodeSizeBits;
    seL4_Word alias = info->empty.start;
    if (!radix || radix >= seL4_WordBits || info->empty.end - alias < 3) {
        stop_fixture();
    }

    start_guard_fixture();
    seL4_Word depth = seL4_WordBits;
    seL4_Word path = seL4_CapInitThreadTCB;
    seL4_CNode root = seL4_CapInitThreadCNode;
    seL4_Word guard = seL4_CNode_CapData_new(1, depth - radix).words[0];
    struct observation result = {MINT_ALIAS, radix, alias, root, root, alias, 0, {0}};
    seL4_Error error = seL4_CNode_Mint(root, alias, depth, root, root, depth, seL4_AllRights, guard);
    record_result(&result, error);
    if (error != seL4_NoError) {
        stop_fixture();
    }

    result.source_root = alias;
    for (unsigned operation = COPY_MATCHING; operation <= COPY_RETRY; operation++) {
        result.operation = operation;
        result.source_path = path;
        if (operation != COPY_MISMATCHING) {
            result.source_path |= (seL4_Word)1 << radix;
        }
        result.destination = alias + (operation == COPY_MATCHING ? 1 : 2);
        error = seL4_CNode_Copy(root, result.destination, depth, alias,
                              result.source_path, depth, seL4_AllRights);
        record_result(&result, error);
    }
    stop_fixture();
}
