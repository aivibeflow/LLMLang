#ifndef RT13_SHARED_SLOT_H
#define RT13_SHARED_SLOT_H

typedef __UINT32_TYPE__ word;

struct slot {
    word flag;
    word payload;
};

#define SLOT_OK 65536u
#define SLOT_EMPTY 0u
#define SLOT_WRONG_TOKEN 1u
#define SLOT_INVALID 2u
#define SLOT_BUSY 3u
#define SLOT_RETRY 4u
#define SLOT_STAGED 5u
#define SLOT_CLAIMED ((word)-1)
#define SLOT_MAX 65535u

void reset(struct slot *slot);
word put(struct slot *slot, word token, word payload, word publish);
word take(struct slot *slot, word token);

#endif
