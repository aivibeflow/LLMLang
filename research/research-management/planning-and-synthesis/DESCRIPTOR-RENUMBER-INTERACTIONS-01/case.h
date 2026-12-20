#ifndef DESCRIPTOR_RENUMBER_CASE_H
#define DESCRIPTOR_RENUMBER_CASE_H

typedef unsigned int u32;
typedef unsigned char byte;

enum { PROBE = 1, READ = 2, CLOSE = 3, TRANSFER = 4 };
struct event { int op, slot, target, error, count, value; };

int input_read(u32 fd, byte *buffer, u32 *actual);
int input_close(u32 fd);
int input_probe(u32 fd);
int input_transfer(u32 mode, u32 from, u32 to);
void perform(u32 mode, u32 from, u32 to, u32 vacant);
int event_count(void);
const struct event *event_base(void);

#endif
