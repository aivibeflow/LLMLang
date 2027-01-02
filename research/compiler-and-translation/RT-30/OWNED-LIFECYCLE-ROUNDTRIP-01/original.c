// The C input retains the checked release path on either transfer outcome.
extern unsigned rt_apply(unsigned operation, unsigned actor, unsigned peer,
                         unsigned handle, unsigned payload);
unsigned c_ingress(unsigned owner, unsigned peer, unsigned payload, unsigned mode)  {
    if (mode != 0u && mode != 1u) { return 6u; }
    unsigned created = rt_apply(0u, owner, 0u, 0u, payload);
    if ((created >> 24u) != 0u) { return created >> 24u; }
    unsigned handle = (created >> 8u) & 65535u;
    unsigned moved = rt_apply(1u, owner, peer, handle, 0u);
    if ((moved >> 24u) != 0u)  {
        unsigned cleanup = rt_apply(3u, owner, 0u, handle, 0u);
        return (moved >> 24u) | ((cleanup >> 24u) << 8u);
    }
    unsigned actor = mode == 0u ? peer : owner;
    unsigned read = rt_apply(2u, actor, 0u, handle, 0u);
    unsigned cleanup = rt_apply(3u, peer, 0u, handle, 0u);
    return (read >> 24u) | ((cleanup >> 24u) << 8u) | ((read & 255u) << 16u);
}
