/* The production static C import serves as a thin bridge to the tested provider. */
#include <dlfcn.h>
#include <stdint.h>
#include <stdlib.h>

typedef uint32_t (*operation)(uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);

uint32_t bridge_apply(uint32_t action, uint32_t actor, uint32_t peer,
                      uint32_t handle, uint32_t payload) {
    static operation call;
    if (!call) {
        call = (operation)dlsym(RTLD_DEFAULT, "rt_apply");
        if (!call) {
            abort();
        }
    }
    return call(action, actor, peer, handle, payload);
}
