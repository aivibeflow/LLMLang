#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
typedef struct { int fd; const char *name; } Lease;
typedef struct { uint8_t count; Lease b, a; } Ready;
static Lease acquire(const char *p, const char *name) {
 int fd=open(p,O_RDONLY); assert(fd>=0);
 unsigned char v=0; ssize_t n=read(fd,&v,1); assert(n==1 && v==42);
 printf("open:%s\n",name); return (Lease){fd,name};
}
static void release(Lease a) {
 int rc=close(a.fd); assert(rc==0);
 errno=0; int live=fcntl(a.fd,F_GETFD); assert(live==-1 && errno==EBADF);
 printf("close:%s\n",a.name);
}
int main(int argc, char **argv) {
 assert(argc==6);
 const char *p=argv[1], *policy=argv[2], *domain=argv[3], *scenario=argv[4];
 long parsed=strtol(argv[5],NULL,10); assert(parsed>=0 && parsed<=255);
 uint8_t count=(uint8_t)parsed;
 Lease a=acquire(p,"A");
 if (!strcmp(scenario,"fail-a")) {puts("fail:A"); release(a); return 2;}
 Lease b=acquire(p,"B"); assert(a.fd!=b.fd);
 if (!strcmp(scenario,"fail-b")) {puts("fail:B"); release(b); release(a); return 2;}
 if (!strcmp(policy,"validated") && (count>8 || (count==0 && !strcmp(domain,"positive")))){
  puts("reject:domain"); release(b); release(a); return 3;
 }
 Ready value={.count=count,.b=b,.a=a};
 printf("publish:%u\n",(unsigned)value.count);
 release(value.b); release(value.a);
 return 0;
}
