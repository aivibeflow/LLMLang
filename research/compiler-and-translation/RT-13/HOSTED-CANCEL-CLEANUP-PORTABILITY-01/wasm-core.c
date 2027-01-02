#define EXTERNAL(name) __attribute__((import_module("fixture"), import_name(name)))
extern int cancelled(void) EXTERNAL("cancelled");
extern int acquire(int role) EXTERNAL("acquire");
extern int write_byte(int role, int value) EXTERNAL("write");
extern int release(int role) EXTERNAL("release");

int run_case(int stop_after_inner_failure)
{
    int first = 0, second = 0, cause = 1, cleanup = 0;
    if (cancelled())
        return 4;
    first = acquire(1);
    if (first <= 0)
        return 12;
    if (!cancelled()) {
        second = acquire(2);
        if (second <= 0)
            cause = 3;
        else if (!write_byte(second, 7))
            cause = 2;
        else
            cause = cancelled() ? 1 : 0;
    }
    if (second > 0 && !release(second))
        cleanup = 2;
    if ((!stop_after_inner_failure || cleanup == 0) && !release(first))
        cleanup |= 1;
    return 4 * cause + cleanup;
}
