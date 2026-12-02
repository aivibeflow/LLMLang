#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <pthread.h>
#include <stdbool.h>
#include <unistd.h>

enum IoPath { HOST_IO, LLMLANG_IO };
enum Operation { READ_ONE, WRITE_ONE };

struct Job {
    pthread_barrier_t ready;
    pthread_barrier_t release;
    enum IoPath path;
    enum Operation operation;
    int descriptor;
    ssize_t count;
    char byte;
    unsigned cleanups;
};

static void barrier_wait(pthread_barrier_t *barrier)
{
    const int result = pthread_barrier_wait(barrier);
    assert(result == 0 || result == PTHREAD_BARRIER_SERIAL_THREAD);
}

static void record_cleanup(void *context)
{
    struct Job *job = context;
    assert(LLMLANG_ERRNO == 41);
    ++job->cleanups;
}

static void *transfer_one(void *context)
{
    struct Job *job = context;
    assert(LLMLANG_ERRNO == 0);
    LLMLANG_ERRNO = 41;
    assert(pthread_setcancelstate(PTHREAD_CANCEL_ENABLE, NULL) == 0);
    assert(pthread_setcanceltype(PTHREAD_CANCEL_DEFERRED, NULL) == 0);
    pthread_cleanup_push(record_cleanup, job);
    barrier_wait(&job->ready);
    barrier_wait(&job->release);
    if (job->operation == READ_ONE) {
        job->count = job->path == LLMLANG_IO
            ? llmlang_c_read(job->descriptor, &job->byte, 1)
            : read(job->descriptor, &job->byte, 1);
    } else {
        job->count = job->path == LLMLANG_IO
            ? llmlang_c_write(job->descriptor, "x", 1)
            : write(job->descriptor, "x", 1);
    }
    assert(LLMLANG_ERRNO == 41);
    pthread_testcancel();
    pthread_cleanup_pop(0);
    return job;
}

static void check_transfer(enum Operation operation, enum IoPath path, bool cancel)
{
    int pipe_ends[2];
    assert(pipe(pipe_ends) == 0);
    assert(fcntl(pipe_ends[0], F_SETFL, O_NONBLOCK) == 0);
    assert(fcntl(pipe_ends[1], F_SETFL, O_NONBLOCK) == 0);
    struct Job job = {
        .path = path, .operation = operation, .count = -99,
        .descriptor = pipe_ends[operation == WRITE_ONE],
    };
    assert(pthread_barrier_init(&job.ready, NULL, 2) == 0);
    assert(pthread_barrier_init(&job.release, NULL, 2) == 0);

    pthread_t thread;
    assert(pthread_create(&thread, NULL, transfer_one, &job) == 0);
    barrier_wait(&job.ready);
    if (cancel)
        assert(pthread_cancel(thread) == 0);
    if (operation == READ_ONE)
        assert(write(pipe_ends[1], "x", 1) == 1);
    barrier_wait(&job.release);

    void *result = NULL;
    assert(pthread_join(thread, &result) == 0);
    assert(result == (cancel ? PTHREAD_CANCELED : (void *)&job));
    assert(job.cleanups == (cancel ? 1u : 0u));
    const bool transferred = !cancel || path == LLMLANG_IO;
    assert(job.count == (transferred ? 1 : -99));
    if (operation == READ_ONE)
        assert(job.byte == (transferred ? 'x' : '\0'));

    char remaining = '\0';
    const ssize_t count = read(pipe_ends[0], &remaining, 1);
    const bool pipe_has_byte = operation == READ_ONE ? !transferred : transferred;
    if (pipe_has_byte) {
        assert(count == 1 && remaining == 'x');
    } else {
        assert(count == -1 && (errno == EAGAIN || errno == EWOULDBLOCK));
    }
    assert(close(pipe_ends[1]) == 0);
    assert(close(pipe_ends[0]) == 0);
    assert(pthread_barrier_destroy(&job.release) == 0);
    assert(pthread_barrier_destroy(&job.ready) == 0);
    assert(LLMLANG_ERRNO == 73);
}

int main(void)
{
    LLMLANG_ERRNO = 73;
    for (enum Operation operation = READ_ONE; operation <= WRITE_ONE; ++operation) {
        check_transfer(operation, HOST_IO, false);
        check_transfer(operation, HOST_IO, true);
        check_transfer(operation, LLMLANG_IO, false);
        check_transfer(operation, LLMLANG_IO, true);
    }
}
