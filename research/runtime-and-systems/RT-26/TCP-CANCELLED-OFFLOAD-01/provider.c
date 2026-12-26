#define _GNU_SOURCE
#include <errno.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

#include "transport.h"

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t gate = PTHREAD_COND_INITIALIZER;
static int mode, payload;
static int entered, released, finished, cleaned, ready;
static int reads, copied, dequeued, worker_word, delivered = -1;
static int hold, charge, ack = -1;
static long long cpu_start, cpu_end;
static struct {
    int code, tid;
} events[16];
static int event_count;
static int competition[2][4], competitor_count;

static void mark(int code)
{
    if (event_count >= 16)
        abort();
    events[event_count].code = code;
    events[event_count].tid = (int)gettid();
    ++event_count;
}

static long long thread_ns(void)
{
    struct timespec time;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &time) != 0)
        abort();
    return (long long)time.tv_sec * 1000000000 + time.tv_nsec;
}

static int initialize(void)
{
    const char *selection = getenv("LLMLANG_OFFLOAD_CANCEL_CASE");
    if (selection == NULL || selection[0] < '0' || selection[0] > '3' || selection[1] != '\0')
        return -1;
    mode = selection[0] - '0';
    payload = (mode % 2) == 0 ? 2 : 7;
    setup_transport();
    hold = 3;
    mark(0);
    sample_transport(0);
    return mode;
}

static int try_settle(int invocation, int outcome)
{
    if (hold != 3)
        return -12;
    if (invocation != 17)
        return -10;
    if (!finished || outcome != worker_word)
        return -11;
    if (delivered != outcome)
        return -13;
    hold = 0;
    charge = outcome & 255;
    return charge;
}

static int finish_case(int terminal)
{
    if (!ready || !finished || !cleaned)
        return -1;
    const int prior_hold = hold, prior_charge = charge;
    const int wrong_identity = try_settle(18, worker_word);
    const int wrong_body = try_settle(17, worker_word ^ 256);
    const int matched = try_settle(17, worker_word);
    const int repeated = try_settle(17, worker_word);
    mark(11);
    sample_transport(11);
    drain_remaining(payload - dequeued);
    if (close(sockets[0]) != 0 || close(sockets[1]) != 0 || close(alias_fd) != 0)
        return -2;
    printf("{\"mode\":%d,\"payload\":%d,\"ack\":%d,\"reads\":%d,\"copied\":%d,\"dequeued\":%d,"
           "\"worker_word\":%d,\"delivered\":%d,\"task_terminal\":%d,\"cpu_ns\":[%lld,%lld],"
           "\"prior_credit\":[%d,%d],\"final_credit\":[%d,%d,%d],\"settlement\":[%d,%d,%d,%d],"
           "\"competition\":[[%d,%d,%d,%d],[%d,%d,%d,%d]],\"events\":[",
           mode, payload, ack, reads, copied, dequeued, worker_word, delivered, terminal, cpu_start, cpu_end,
           prior_hold, prior_charge, hold, charge, 5 - hold - charge, wrong_identity, wrong_body, matched, repeated,
           competition[0][0], competition[0][1], competition[0][2], competition[0][3],
           competition[1][0], competition[1][1], competition[1][2], competition[1][3]);
    for (int index = 0; index < event_count; ++index)
        printf("%s[%d,%d]", index == 0 ? "" : ",", events[index].code, events[index].tid);
    printf("]");
    print_transport();
    return 0;
}

int offload_cancel_budget_control(int operation, int value)
{
    pthread_mutex_lock(&lock);
    int result = 0;
    switch (operation) {
    case 0:
        result = initialize();
        break;
    case 1:
        mark(1);
        break;
    case 2:
        result = entered;
        break;
    case 3: {
        if (competitor_count >= 2 || value != 3)
            abort();
        int success = value <= 5 - hold - charge;
        competition[competitor_count][0] = hold;
        competition[competitor_count][1] = charge;
        competition[competitor_count][2] = reads;
        competition[competitor_count][3] = success;
        ++competitor_count;
        if (success)
            hold += value;
        mark(3);
        result = success;
        break;
    }
    case 4:
        ack = value;
        mark(4);
        sample_transport(4);
        break;
    case 5:
        result = value != 0 || finished || cleaned || reads;
        mark(5);
        break;
    case 6:
        released = 1;
        mark(6);
        pthread_cond_signal(&gate);
        break;
    case 8:
        delivered = value;
        mark(8);
        break;
    case 9:
        if (!finished || value != 17)
            abort();
        cleaned = 1;
        mark(9);
        break;
    case 10:
        ready = value;
        mark(10);
        break;
    case 11:
        result = finish_case(value);
        break;
    case 12:
        if (!entered || released || reads || hold != 3 || ack < 0)
            abort();
        mark(12);
        result = send_and_peek(payload);
        break;
    default:
        abort();
    }
    pthread_mutex_unlock(&lock);
    return result;
}

int offload_cancel_budget_receive(int invocation)
{
    pthread_mutex_lock(&lock);
    if (invocation != 17 || hold != 3 || entered)
        abort();
    entered = 1;
    mark(2);
    sample_transport(2);
    struct timespec until;
    if (clock_gettime(CLOCK_REALTIME, &until) != 0)
        abort();
    until.tv_sec += 5;
    while (!released) {
        if (pthread_cond_timedwait(&gate, &lock, &until) != 0)
            abort();
    }
    unsigned char bytes[3] = {0};
    cpu_start = thread_ns();
    const int prefix = payload < 3 ? payload : 3;
    ssize_t amount = recv(sockets[1], bytes, sizeof bytes, MSG_DONTWAIT);
    cpu_end = thread_ns();
    if (amount != prefix)
        abort();
    ++reads;
    dequeued = (int)amount;
    copied = (int)amount;
    worker_word = (bytes[2] << 24) | (bytes[1] << 16) | (bytes[0] << 8) | copied;
    finished = 1;
    mark(7);
    sample_transport(7);
    pthread_mutex_unlock(&lock);
    errno = 0;
    return worker_word;
}
