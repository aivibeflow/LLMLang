#ifndef PIPE_EOF_CASE_H
#define PIPE_EOF_CASE_H

typedef unsigned int u32;
typedef unsigned char byte;
struct event { int operation, error, count, bytes; };

int input_read(u32 fd, byte *buffer, u32 count, u32 *actual);
int input_close(u32 fd);
int input_probe(u32 fd);
int perform(void);
int event_count(void);
const struct event *event_base(void);

#endif
