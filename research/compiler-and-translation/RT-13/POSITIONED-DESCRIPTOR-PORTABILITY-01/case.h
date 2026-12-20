#ifndef POSITIONED_DESCRIPTOR_CASE_H
#define POSITIONED_DESCRIPTOR_CASE_H

typedef unsigned int u32;
typedef unsigned char byte;

enum operation { OPEN = 1, SEEK, PREAD, PWRITE, TELL, READ, WRITE, CLOSE, PROBE };

struct observation {
    int operation;
    int role;
    int error;
    int value;
    int payload;
};

int fx_open(int writable, u32 *descriptor);
int fx_seek(u32 fd, int value, int *result);
int fx_tell(u32 fd, int *result);
int fx_pread(u32 fd, byte *data, u32 len, int offset, u32 *actual);
int fx_pwrite(u32 fd, const byte *data, u32 len, int offset, u32 *actual);
int fx_read(u32 fd, byte *data, u32 len, u32 *actual);
int fx_write(u32 fd, const byte *data, u32 len, u32 *actual);
int fx_close(u32 fd);
int fx_probe(u32 fd);
int perform(int read_only, int count, int offset, int mutation);
int event_count(void);
const struct observation *event_base(void);

#endif
