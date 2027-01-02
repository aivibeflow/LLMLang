/* Guest-only resource manager. All objects come from the initial RAM caps. */
#include <sel4/sel4.h>

enum slot { POOL, B_REGION, A_REGION, B0, B1, B2, B3, FRAME, PT, THREAD,
            TABLE, EP, LOAN, OVER, SCRATCH, SLOTS };
enum { CENTRAL, PARTITIONED };
#define ROOT seL4_CapInitThreadCNode
#define PAGE seL4_X86_4K
typedef seL4_Word word;
struct receipt {
    unsigned generation, policy, owner, pending, left, count;
    unsigned addresses[7];
    unsigned events[48];
};
_Static_assert(sizeof(struct receipt) == 244, "wire layout");
_Static_assert(seL4_TCBBits == 11 && seL4_EndpointBits == 4 && seL4_SlotBits == 5, "sizes");
volatile struct receipt records[20000];
volatile word state[8]; /* input, slots, complete, error, reserved, outstanding, returned, bytes */
extern void stopped(void) __attribute__((noreturn));
static volatile struct receipt *row;
static word first;

static void fail(unsigned reason)
{
    state[3] = reason;
    stopped();
}

void __assert_fail(const char *expr, const char *file, int line, const char *fn)
{
    fail(1000 + line);
}

/* Wire order: kind, relative source, target, type, size, count, return code. */
static unsigned event(unsigned kind, unsigned src, unsigned dst,
                      unsigned type, unsigned bits, unsigned n)
{
    return kind << 28 | src << 24 | dst << 20 | type << 15 | bits << 11 | n << 8;
}

static void expect(unsigned request, int code, int expected)
{
    if (row->count >= 48) fail(1);
    row->events[row->count++] = request | code;
    if (code != expected) fail(2);
}

static void make(word source, word type, unsigned bits, unsigned dest, unsigned n, int expected)
{
    unsigned src = source == state[0] ? 15 : source-first;
    expect(event(1, src, dest, type, bits, n),
           seL4_Untyped_Retype(source, type, bits, ROOT, 0, 0, first + dest, n), expected);
}

static void drop(unsigned i)
{
    expect(event(2, i, 0, 0, 0, 0), seL4_CNode_Delete(ROOT, first+i, 64), 0);
}

/* The scratch slot must stay empty. A live source would make Copy succeed. */
static void absent(unsigned i)
{
    expect(event(3, i, SCRATCH, 0, 0, 0), seL4_CNode_Copy(ROOT, first+SCRATCH, 64, ROOT, first+i, 64, seL4_AllRights),
           seL4_FailedLookup);
}

static void address(unsigned i, unsigned index)
{
    seL4_X86_Page_GetAddress_t r = seL4_X86_Page_GetAddress(first+i);
    expect(event(4, i, 0, 0, 0, 0), r.error, 0);
    if (r.paddr >= (1ul << 32)) fail(3);
    row->addresses[index] = r.paddr;
}

static void cycle(word source, unsigned policy, unsigned generation)
{
    row = &records[state[2]];
    row->generation = generation;
    row->policy = policy;
    row->owner = 1; /* A */
    state[4] = 32768;
    make(source, seL4_UntypedObject, 15, POOL, 1, 0);
    word a = first + POOL, b = a;
    if (policy == PARTITIONED) {
        make(a, seL4_UntypedObject, 14, B_REGION, 2, 0);
        b = first + B_REGION;
        a = first + A_REGION;
    }
    /* Fail halfway through a transaction, then roll back the only live cap. */
    make(a, seL4_TCBObject, 0, THREAD, 1, 0);
    make(a, seL4_EndpointObject, 0, THREAD, 1, seL4_DeleteFirst);
    drop(THREAD);
    absent(THREAD);
    make(b, PAGE, 0, B0, 4, 0);
    for (unsigned i = 0; i < 4; ++i) address(B0+i, i);
    make(a, PAGE, 0, FRAME, 1, 0);
    make(a, seL4_X86_PageTableObject, 0, PT, 1, 0);
    make(a, seL4_TCBObject, 0, THREAD, 1, 0);
    make(a, seL4_CapTableObject, 6, TABLE, 1, 0);
    make(a, seL4_EndpointObject, 0, EP, 1, 0);
    address(FRAME, 4);
    expect(event(3, FRAME, LOAN, 0, 0, 0), seL4_CNode_Copy(ROOT, first+LOAN, 64, ROOT, first+FRAME, 64, seL4_AllRights), 0);
    state[5]++;
    row->pending = state[5];
    address(LOAN, 5);
    make(a, PAGE, 0, OVER, 1, seL4_NotEnoughMemory);
    row->left = seL4_GetMR(0);
    absent(OVER);
    /* Cancel the live loan before releasing any accounting credit. */
    if (policy == PARTITIONED) {
        expect(event(5, a-first, 0, 0, 0, 0), seL4_CNode_Revoke(ROOT, a, 64), 0);
        drop(A_REGION);
    } else {
        drop(LOAN);
        for (unsigned i = FRAME; i <= EP; ++i) drop(i);
    }
    for (unsigned i = FRAME; i <= LOAN; ++i) absent(i);
    state[5]--;
    address(B3, 6);
    if (policy == PARTITIONED) {
        expect(event(5, b-first, 0, 0, 0, 0), seL4_CNode_Revoke(ROOT, b, 64), 0);
        drop(B_REGION);
    } else {
        for (unsigned i = B0; i <= B3; ++i) drop(i);
    }
    for (unsigned i = B_REGION; i <= B3; ++i) absent(i);
    /* Require a fresh full-size retype before returning the parent credit. */
    make(first+POOL, seL4_UntypedObject, 15, OVER, 1, 0);
    drop(OVER);
    drop(POOL);
    absent(POOL);
    absent(OVER);
    state[4] = 0;
    state[6] += 32768;
    state[2]++;
}

void root_main(seL4_BootInfo *info)
{
    seL4_SetIPCBuffer(info->ipcBuffer);
    first = info->empty.start;
    if (first + SLOTS > info->empty.end) fail(4);
    state[1] = first;
    state[7] = sizeof(records) + sizeof(state) + sizeof(first) + sizeof(row);
    for (word cap = info->untyped.start; cap < info->untyped.end; ++cap) {
        seL4_UntypedDesc *d = &info->untypedList[cap - info->untyped.start];
        if (d->isDevice || d->sizeBits < 15) continue;
        state[0] = cap;
        for (unsigned generation = 1; generation <= CYCLES; ++generation) {
            cycle(cap, generation & 1, generation);
            cycle(cap, !(generation & 1), generation);
        }
        return;
    }
    fail(5);
}
