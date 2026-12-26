// PC99 non-MCS sel4test integration. All managers and borrowers are trusted.
#include <autoconf.h>
#include <sel4/sel4.h>
#include <stdio.h>
#include <inttypes.h>
#include <vka/object.h>
#include <vka/capops.h>
#include "../helpers.h"

typedef seL4_Word word;
enum policy { CENTRAL, DELEGATED };
typedef struct {
    vka_t *vka;
    vka_object_t pool;
    cspacepath_t root;
    enum policy policy;
} arena_t;

typedef struct {
    helper_thread_t helper;
    cspacepath_t region;
    word owner, cnode, first, count;
} service_t;

// Every operation records its concrete source, destination, reply and payload.
// Owner zero denotes the arena. Nonzero owners identify process generations.
static int receipt(arena_t *a, word owner, const char *op, word src, word dst, int rc, word value)
{
    printf("PAIR %d %" PRIuPTR " %s %" PRIuPTR " %" PRIuPTR " %d %" PRIuPTR "\n",
           a->policy, owner, op, src, dst, rc, value);
    fflush(stdout);
    return rc;
}

#define CHECK(call) do { int status_ = (call); if (status_) return status_; } while (0)

static int reserve(arena_t *a, word bits)
{
    int rc = vka_alloc_untyped(a->vka, bits, &a->pool);
    CHECK(receipt(a, 0, "reserve", bits, a->pool.cptr, rc, a->pool.ut));
    vka_cspace_make_path(a->vka, a->pool.cptr, &a->root);
    return 0;
}

static int take_slot(arena_t *a, word owner, cspacepath_t *path)
{
    int rc = vka_cspace_alloc_path(a->vka, path);
    return receipt(a, owner, "take", a->root.root, path->capPtr, rc, 0);
}

static int release_slot(arena_t *a, word owner, cspacepath_t *path)
{
    int rc = vka_cnode_delete(path);
    CHECK(receipt(a, owner, "delete", path->root, path->capPtr, rc, 0));
    vka_cspace_free_path(a->vka, *path);
    return receipt(a, owner, "free", path->root, path->capPtr, 0, 0);
}

static int partition(arena_t *a, service_t *s, word bits)
{
    CHECK(take_slot(a, s->owner, &s->region));
    int rc = vka_untyped_retype(&a->pool, seL4_UntypedObject, bits, 1, &s->region);
    return receipt(a, s->owner, "partition", a->pool.cptr, s->region.capPtr, rc, bits);
}

// A child with a region creates its own frames. Otherwise the parent has
// already populated its slots. Transfer replies by IPC, never by shared memory.
static void send_result(word ep, word slot, word status, word value)
{
    seL4_SetMR(0, slot);
    seL4_SetMR(1, status);
    seL4_SetMR(2, value);
    seL4_Send(ep, seL4_MessageInfo_new(0, 0, 0, 3));
}

static int borrower(word ep, word region, word first, word requested)
{
    word count = 0;
    for (; count < requested; ++count) {
        word slot = first + count;
        if (region) {
            int rc = seL4_Untyped_Retype(region, seL4_X86_4K, 0, SEL4UTILS_CNODE_SLOT,
                                         0, 0, slot, 1);
            word left = rc == seL4_NotEnoughMemory ? seL4_GetMR(0) : 0;
            send_result(ep, slot, rc, left);
            if (rc) break;
        }
        seL4_X86_Page_GetAddress_t page = seL4_X86_Page_GetAddress(slot);
        send_result(ep, slot, page.error, page.error ? 0 : page.paddr);
    }
    // Wait with all successful leases live, then independently reread each.
    seL4_Word badge;
    seL4_Recv(ep, &badge);
    for (word i = 0; i < count; ++i) {
        seL4_X86_Page_GetAddress_t page = seL4_X86_Page_GetAddress(first + i);
        send_result(ep, first + i, page.error, page.error ? 0 : page.paddr);
    }
    return 0;
}

static int receive(arena_t *a, service_t *s, const char *op, word slot)
{
    word badge;
    seL4_MessageInfo_t tag = seL4_Recv(s->helper.local_endpoint.cptr, &badge);
    if (seL4_MessageInfo_get_length(tag) != 3 || seL4_GetMR(0) != slot) return -1;
    return receipt(a, s->owner, op, s->cnode, slot, seL4_GetMR(1), seL4_GetMR(2));
}

// A capacity miss leaves a partially built service for explicit rollback.
// The supervisor alone owns the arena. Each lease is a frame in a child CNode.
static int construct(env_t env, arena_t *a, service_t *s, word requested)
{
    create_helper_process(env, &s->helper);
    sel4utils_process_t *p = &s->helper.process;
    s->cnode = p->cspace.cptr;
    s->count = 0;
    bool delegated = a->policy == DELEGATED;
    word next = p->cspace_next_free;
    if (next + requested + delegated + 1 > BIT(p->cspace_size)) return -1;
    receipt(a, s->owner, "open", s->cnode, next, 0, requested);
    word region = 0;
    if (delegated) {
        region = next++;
        cspacepath_t to = {.root=s->cnode, .capPtr=region, .capDepth=p->cspace_size};
        int rc = vka_cnode_copy(&to, &s->region, seL4_AllRights);
        CHECK(receipt(a, s->owner, "delegate", s->region.capPtr, region, rc, 0));
    }
    s->first = next;
    p->cspace_next_free = next + requested;
    word inspect = requested;
    if (!delegated) {
        for (word i = 0; i < requested; ++i) {
            int rc = seL4_Untyped_Retype(a->pool.cptr, seL4_X86_4K, 0, s->cnode,
                                         0, 0, next + i, 1);
            word left = rc == seL4_NotEnoughMemory ? seL4_GetMR(0) : 0;
            receipt(a, s->owner, "central", s->cnode, next + i, rc, left);
            if (rc == seL4_NotEnoughMemory) {
                inspect = i;
                break;
            }
            if (rc) return rc;
        }
    }
    // start_helper copies its local endpoint into exactly the next slot.
    word ep = p->cspace_next_free;
    start_helper(env, &s->helper, borrower, ep, region, next, inspect);
    for (word i = 0; i < inspect; ++i) {
        if (delegated) {
            int rc = receive(a, s, "local", next + i);
            if (rc == seL4_NotEnoughMemory) break;
            if (rc) return rc;
        }
        CHECK(receive(a, s, "address", next + i));
        s->count++;
    }
    return receipt(a, s->owner, "pending", s->cnode, ep, 0, s->count);
}

static int retire(env_t env, arena_t *a, service_t *s)
{
    seL4_Send(s->helper.local_endpoint.cptr, seL4_MessageInfo_new(0, 0, 0, 0));
    for (word i = 0; i < s->count; ++i) {
        CHECK(receive(a, s, "reread", s->first + i));
    }
    int rc = wait_for_helper(&s->helper);
    CHECK(receipt(a, s->owner, "join", s->cnode, 0, rc, s->count));
    if (a->policy == DELEGATED) {
        rc = vka_cnode_revoke(&s->region);
        CHECK(receipt(a, s->owner, "revoke", s->region.capPtr, s->cnode, rc, s->count));
    } else {
        for (word i = 0; i < s->count; ++i) {
            rc = seL4_CNode_Delete(s->cnode, s->first + i, s->helper.process.cspace_size);
            CHECK(receipt(a, s->owner, "cancel", s->cnode, s->first + i, rc, 0));
        }
    }
    cleanup_helper(env, &s->helper);
    return receipt(a, s->owner, "close", s->cnode, 0, 0, 0);
}

// Refill the very same untyped without first returning it to allocman.
static int refill(arena_t *a, cspacepath_t *slots, word pages)
{
    for (word i = 0; i < pages; ++i) {
        CHECK(take_slot(a, 0, &slots[i]));
        int rc = vka_untyped_retype(&a->pool, seL4_X86_4K, seL4_PageBits, 1, &slots[i]);
        CHECK(receipt(a, 0, "refill", a->pool.cptr, slots[i].capPtr, rc, i));
        seL4_X86_Page_GetAddress_t page = seL4_X86_Page_GetAddress(slots[i].capPtr);
        CHECK(receipt(a, 0, "reuse", a->root.root, slots[i].capPtr, page.error,
                      page.error ? 0 : page.paddr));
    }
    for (word i = 0; i < pages; ++i) CHECK(release_slot(a, 0, &slots[i]));
    return 0;
}

static int exercise(env_t env, arena_t *a)
{
    service_t b = {.owner=1}, partial = {.owner=2}, replacement = {.owner=3};
    cspacepath_t slots[4] = {0};
    receipt(a, 0, "begin", a->root.root, a->pool.cptr, 0, a->pool.ut);
    if (a->policy == DELEGATED) {
        CHECK(partition(a, &b, 13));
        CHECK(partition(a, &partial, 13));
        replacement.region = partial.region;
    }
    CHECK(construct(env, a, &b, 2));
    CHECK(construct(env, a, &partial, 3));
    CHECK(retire(env, a, &partial));
    CHECK(construct(env, a, &replacement, 1));
    CHECK(retire(env, a, &replacement));
    CHECK(retire(env, a, &b));
    if (a->policy == DELEGATED) {
        CHECK(release_slot(a, partial.owner, &partial.region));
        CHECK(release_slot(a, b.owner, &b.region));
    }
    CHECK(refill(a, slots, 4));
    return receipt(a, 0, "end", a->root.root, a->pool.cptr, 0, a->pool.ut);
}

static int paired(env_t env)
{
    arena_t a = {.vka=&env->vka, .policy=CENTRAL};
    test_assert_fatal(reserve(&a, 14) == 0);
    test_assert_fatal(exercise(env, &a) == 0);
    a.policy = DELEGATED;
    test_assert_fatal(exercise(env, &a) == 0);
    test_assert_fatal(release_slot(&a, 0, &a.root) == 0);
    vka_utspace_free(a.vka, a.pool.type, a.pool.size_bits, a.pool.ut);
    receipt(&a, 0, "return", a.pool.cptr, 0, 0, a.pool.ut);
    return sel4test_get_result();
}
DEFINE_TEST(DOMAINPAIR0001, "Compare central and child-managed frame reuse", paired, true)
