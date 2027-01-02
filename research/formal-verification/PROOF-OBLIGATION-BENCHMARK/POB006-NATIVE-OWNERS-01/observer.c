/* Only trace inert fixture tokens. No resource is created or released here. */
#include <stdio.h>

int observe_cleanup_event(int event) {
    printf("e:%d\n", event);
    fflush(stdout);
    return event;
}
