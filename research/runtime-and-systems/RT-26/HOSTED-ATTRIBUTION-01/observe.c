/* Linux x86-64. Only the linked research binary uses these forwarding probes. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

static int watched[3] = {-1, -1, -1};
static _Atomic unsigned index_next;
static struct record { int tid, slot; long ns, size, result, span, resident; } records[512];

void watch(int a, int c, int b) {
    watched[0]=a; watched[1]=c; watched[2]=b;
}
static void append(int slot, long ns, long size, long result, long span, long resident) {
    unsigned n = atomic_fetch_add(&index_next, 1);
    if (n >= 512) abort();
    records[n] = (struct record){gettid(),slot,ns,size,result,span,resident};
}
void dump(void) {
    for (unsigned n=0; n<index_next; ++n) {
        struct record r=records[n];
        printf("probe %d %d %ld %ld %ld %ld %ld\n",r.tid,r.slot,r.ns,r.size,r.result,r.span,r.resident);
    }
}
int __real_clock_gettime(clockid_t, struct timespec *);
int __wrap_clock_gettime(clockid_t id, struct timespec *t) {
    int rc=__real_clock_gettime(id,t);
    if (!rc && id==CLOCK_THREAD_CPUTIME_ID)
        append(-1,t->tv_sec*1000000000L+t->tv_nsec,0,0,0,0);
    return rc;
}
static long stamp(void) {
    struct timespec t;
    if (__real_clock_gettime(CLOCK_THREAD_CPUTIME_ID,&t)) abort();
    return t.tv_sec*1000000000L+t.tv_nsec;
}
static _Thread_local int pending = -1;
static _Thread_local uintptr_t expected_begin, expected_end;
int __real_mincore(void *, size_t, unsigned char *);
int __wrap_mincore(void *addr, size_t len, unsigned char *bits) {
    int rc = __real_mincore(addr, len, bits);
    if (pending >= 0) {
        int saved = errno;
        if (rc || (uintptr_t)addr != expected_begin || len != expected_end-expected_begin)
            abort();
        long bytes = 0;
        for (size_t i=0; i<len/4096; ++i) bytes += (bits[i]&1)*4096;
        append(pending,stamp(),0,-2,len,bytes);
        pending = -1;
        errno = saved;
    }
    return rc;
}
ssize_t __real_read(int, void *, size_t);
ssize_t __wrap_read(int fd, void *buf, size_t size) {
    int slot=-1;
    for (int i=0;i<3;i++) if (fd==watched[i]) slot=i;
    if (slot<0) return __real_read(fd,buf,size);
    append(slot,stamp(),size,-1,0,0);
    ssize_t n=__real_read(fd,buf,size);
    int saved=errno;
    uintptr_t begin=((uintptr_t)buf+4095)&~(uintptr_t)4095;
    uintptr_t end=((uintptr_t)buf+size)&~(uintptr_t)4095;
    unsigned char pages[16];
    if (end<=begin || end-begin>sizeof(pages)*4096 || __real_mincore((void *)begin,end-begin,pages)) abort();
    long resident=0;
    for (size_t i=0;i<(end-begin)/4096;i++) resident+=(pages[i]&1)*4096;
    if (pending >= 0) abort();
    pending = slot;
    expected_begin = begin;
    expected_end = end;
    append(slot,stamp(),size,n,end-begin,resident);
    errno=saved;
    return n;
}
