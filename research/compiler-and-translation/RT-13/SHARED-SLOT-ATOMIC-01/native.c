#include "slot.h"
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct request {
    struct slot *slot;
    pthread_barrier_t *start;
    word token;
    word payload;
    word publish;
    unsigned int polls;
    word result;
};

static void require(int condition) {
    if (!condition) {
        fputs("invalid native harness operation\n", stderr);
        exit(1);
    }
}

static void start_at_barrier(pthread_barrier_t *start) {
    if (start != NULL) {
        int result = pthread_barrier_wait(start);
        require(result == 0 || result == PTHREAD_BARRIER_SERIAL_THREAD);
    }
}

static void *produce(void *argument) {
    struct request *request = argument;
    start_at_barrier(request->start);
    request->result = put(request->slot, request->token, request->payload, request->publish);
    return NULL;
}

static void *consume(void *argument) {
    struct request *request = argument;
    start_at_barrier(request->start);
    for (unsigned int i = 0; i < request->polls; ++i) {
        request->result = take(request->slot, request->token);
        if (request->result != SLOT_EMPTY) {
            break;
        }
    }
    return NULL;
}

int main(void) {
    struct slot slot;
    char command[8];
    reset(&slot);
    while (scanf("%7s", command) == 1) {
        if (strcmp(command, "reset") == 0) {
            reset(&slot);
            puts("reset");
        } else if (strcmp(command, "snap") == 0) {
            const word observed_flag = __atomic_load_n(&slot.flag, __ATOMIC_RELAXED);
            const word observed_payload = __atomic_load_n(&slot.payload, __ATOMIC_RELAXED);
            printf("snap %u %u\n", observed_flag, observed_payload);
        } else if (strcmp(command, "put") == 0) {
            struct request request = {.slot = &slot};
            pthread_t producer;
            require(scanf("%u %u %u", &request.token, &request.payload, &request.publish) == 3);
            require(pthread_create(&producer, NULL, produce, &request) == 0);
            require(pthread_join(producer, NULL) == 0);
            printf("put %u\n", request.result);
        } else if (strcmp(command, "take") == 0) {
            struct request request = {.slot = &slot, .polls = 1};
            pthread_t consumer;
            require(scanf("%u", &request.token) == 1);
            require(pthread_create(&consumer, NULL, consume, &request) == 0);
            require(pthread_join(consumer, NULL) == 0);
            printf("take %u\n", request.result);
        } else if (strcmp(command, "race") == 0) {
            pthread_barrier_t start;
            struct request producer = {.slot = &slot, .start = &start, .publish = 1};
            struct request consumer = {.slot = &slot, .start = &start};
            pthread_t actors[2];
            require(scanf("%u %u %u", &producer.token, &producer.payload, &consumer.polls) == 3);
            consumer.token = producer.token;
            require(pthread_barrier_init(&start, NULL, 3) == 0);
            require(pthread_create(&actors[0], NULL, produce, &producer) == 0);
            require(pthread_create(&actors[1], NULL, consume, &consumer) == 0);
            start_at_barrier(&start);
            require(pthread_join(actors[0], NULL) == 0);
            require(pthread_join(actors[1], NULL) == 0);
            require(pthread_barrier_destroy(&start) == 0);
            printf("race %u %u\n", producer.result, consumer.result);
        } else {
            require(0);
        }
    }
    return 0;
}
