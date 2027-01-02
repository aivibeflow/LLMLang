#ifdef __wasm__
#define LEASE_IMPORT(name) __attribute__((import_module("llmlang_lease"), import_name(#name)))
#else
#define LEASE_IMPORT(name)
#endif

extern LEASE_IMPORT(acquire) int lease_acquire(int grant);
extern LEASE_IMPORT(write) int lease_write(int handle, const unsigned char *data, int length);
extern LEASE_IMPORT(close) int lease_close(int handle);

/* Validate the signed input before taking responsibility for a host descriptor. */
int transfer(long long requested, int grant, int skip_close) {
    static const unsigned char payload[] = {'a', 'b', 'c'};
    if (requested < 0 || requested > (long long)sizeof payload)
        return 4;
    int handle = lease_acquire(grant);
    if (handle < 0)
        return 8;
    int status = lease_write(handle, payload, (int)requested) == requested ? 0 : 1;
    if (!skip_close && lease_close(handle) != 0)
        status |= 2;
    return status;
}
