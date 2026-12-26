// Development integration for the PC99 sel4test-tests application.
#include <autoconf.h>
#include <sel4/sel4.h>
#include <stdio.h>
#include <inttypes.h>
#include <vka/object.h>
#include <vka/capops.h>
#include "../helpers.h"

typedef struct {
    vka_t *vka;
    unsigned generation;
    vka_object_t ut;
    cspacepath_t backing, frame, borrower;
    seL4_Word paddr;
    bool bytes, backing_slot, frame_slot, live_frame, leased, child_slot;
} account_t;

// Slot identities survive release. Flags describe the post-event balance.
// A frame occupies the charged untyped. Its bytes are never added again.
static int event(account_t *a, const char *op, int rc)
{
    printf("VKA %u %s %d %" PRIuPTR " %" PRIuPTR " %" PRIuPTR " %" PRIuPTR
           " %" PRIuPTR " %" PRIuPTR " %" PRIuPTR " %u %u %u %u %u %u\n",
           a->generation, op, rc, a->borrower.root, a->borrower.capPtr,
           a->backing.root, a->backing.capPtr, a->frame.capPtr, a->ut.ut,
           a->paddr, a->bytes ? 1u << seL4_PageBits : 0u, (unsigned)a->backing_slot,
           (unsigned)a->frame_slot, (unsigned)a->live_frame, (unsigned)a->leased,
           (unsigned)a->child_slot);
    fflush(stdout);
    return rc;
}

// Single owner. Call only with a zeroed record and a fresh, suspended process.
// One exclusive child slot is retained until this process is destroyed.
static int issue(account_t *a, vka_t *vka, sel4utils_process_t *p, unsigned generation)
{
    a->vka = vka;
    a->generation = generation;
    a->borrower.root = p->cspace.cptr;
    a->borrower.capDepth = p->cspace_size;
    a->borrower.capPtr = p->cspace_next_free;
    if (!vka->utspace_free || !vka->cspace_free ||
        p->cspace_next_free >= BIT(p->cspace_size)) {
        return event(a, "unavailable", -1);
    }
    int rc = vka_alloc_untyped(vka, seL4_PageBits, &a->ut);
    if (rc) return event(a, "allocate", rc);
    vka_cspace_make_path(vka, a->ut.cptr, &a->backing);
    a->bytes = a->backing_slot = true;
    event(a, "allocate", 0);

    rc = vka_cspace_alloc_path(vka, &a->frame);
    a->frame_slot = !rc;
    if (event(a, "slot", rc)) return rc;
    rc = vka_untyped_retype(&a->ut, seL4_X86_4K, seL4_PageBits, 1, &a->frame);
    a->live_frame = !rc;
    if (event(a, "retype", rc)) return rc;
    seL4_X86_Page_GetAddress_t addr = seL4_X86_Page_GetAddress(a->frame.capPtr);
    if (!addr.error) a->paddr = addr.paddr;
    if (event(a, "address", addr.error)) return addr.error;

    rc = vka_cnode_copy(&a->borrower, &a->frame, seL4_CapRights_new(0, 0, 1, 0));
    if (!rc) {
        p->cspace_next_free++;
        a->leased = a->child_slot = true;
    }
    return event(a, "lend", rc);
}

// Also rolls back partial construction. Stop at the first failed deletion.
// Never recycle storage while a tracked child cap may still exist.
static int settle(account_t *a)
{
    int rc;
    if (a->leased) {
        rc = vka_cnode_delete(&a->borrower);
        if (!rc) a->leased = false;
        if (event(a, "cancel", rc)) return rc;
    }
    if (a->live_frame) {
        rc = vka_cnode_delete(&a->frame);
        if (!rc) a->live_frame = false;
        if (event(a, "delete_frame", rc)) return rc;
    }
    if (a->frame_slot) {
        vka_cspace_free_path(a->vka, a->frame);
        a->frame_slot = false;
        event(a, "return_frame_slot", 0);
    }
    if (a->backing_slot) {
        rc = vka_cnode_delete(&a->backing);
        if (rc) return event(a, "delete_untyped", rc);
        event(a, "delete_untyped", 0);
        vka_cspace_free_path(a->vka, a->backing);
        a->backing_slot = false;
        event(a, "return_ut_slot", 0);
        vka_utspace_free(a->vka, a->ut.type, a->ut.size_bits, a->ut.ut);
        a->bytes = false;
        event(a, "return_cookie", 0);
    }
    return 0;
}

static int inspect_frame(seL4_Word cap, seL4_Word expected, seL4_Word x, seL4_Word y)
{
    seL4_X86_Page_GetAddress_t addr = seL4_X86_Page_GetAddress(cap);
    return addr.error ? addr.error : (addr.paddr != expected);
}

static int domain_vka(env_t env)
{
    helper_thread_t first, sibling;
    account_t a = {0}, b = {0};
    create_helper_process(env, &first);
    create_helper_process(env, &sibling);
    int rc = issue(&a, &env->vka, &first.process, 1);
    if (!rc) rc = issue(&b, &env->vka, &sibling.process, 2);
    if (!rc) {
        if (a.borrower.root == b.borrower.root || a.paddr == b.paddr) {
            rc = event(&b, "collision", -1);
        }
        event(&b, "pending", 0);
    }
    test_assert_fatal(settle(&a) == 0);
    cleanup_helper(env, &first);
    a.child_slot = false;
    event(&a, "helper_cleanup", 0);
    if (!rc) {
        start_helper(env, &sibling, inspect_frame, b.borrower.capPtr, b.paddr, 0, 0);
        rc = event(&b, "inspect", wait_for_helper(&sibling));
    }
    test_assert_fatal(settle(&b) == 0);
    cleanup_helper(env, &sibling);
    b.child_slot = false;
    event(&b, "helper_cleanup", 0);
    test_assert(rc == 0);
    return sel4test_get_result();
}
DEFINE_TEST(DOMAINVKA0001, "Cancel a frame loan before sibling inspection", domain_vka, true)
