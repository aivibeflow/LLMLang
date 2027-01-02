extern "C" int fixture_cancelled();
extern "C" int fixture_acquire(int owner);
extern "C" int fixture_write(int owner, int value);
extern "C" int fixture_release(int owner);

class Owner {
public:
    Owner(int role, int &failures, bool stop_after_inner_failure)
        : handle(fixture_acquire(role)), cleanup(failures), skip_outer(stop_after_inner_failure) {}
    Owner(const Owner &) = delete;
    Owner &operator=(const Owner &) = delete;

    ~Owner()
    {
        if (handle <= 0 || (handle == 1 && skip_outer && (cleanup & 2)))
            return;
        if (!fixture_release(handle))
            cleanup |= 1 << (handle - 1);
    }

    int id() const { return handle; }

private:
    int handle;
    int &cleanup;
    bool skip_outer;
};

static int operation(int &cleanup, bool early_stop)
{
    if (fixture_cancelled())
        return 1;
    Owner first(1, cleanup, early_stop);
    if (first.id() <= 0)
        return 3;
    if (fixture_cancelled())
        return 1;
    Owner second(2, cleanup, early_stop);
    if (second.id() <= 0)
        return 3;
    if (!fixture_write(second.id(), 7))
        return 2;
    return fixture_cancelled() ? 1 : 0;
}

extern "C" int run_case(int mutant)
{
    int cleanup = 0;
    int cause = operation(cleanup, mutant != 0);
    return 4 * cause + cleanup;
}
