/* A bounded event recorder for a sequential synthetic scan. */
#include <stddef.h>

#define MAX_EVENTS 30

int pob040_event(int command)
{
    static int events[MAX_EVENTS];
    static int length;

    if (command == -1) {
        length = 0;
        return 0;
    }
    if (command == -2)
        return length;
    if (command < -2) {
        if (command < -MAX_EVENTS - 2)
            return -1;
        int index = -3 - command;
        return index < length ? events[index] : -1;
    }
    if (command > 4 || length == MAX_EVENTS)
        return -1;
    events[length++] = command;
    return 0;
}
