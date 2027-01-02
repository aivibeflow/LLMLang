static int cell;
static int trace;

int rt13_occurrence_reset(int initial)
{
    cell = initial;
    trace = 0;
    return 0;
}

int rt13_occurrence_read(int marker)
{
    (void)marker;
    trace = trace * 32 + 10 + cell;
    return cell;
}

int rt13_occurrence_write(int value)
{
    cell = value;
    trace = trace * 32 + 20 + cell;
    return 0;
}

int rt13_occurrence_finish(int marker)
{
    (void)marker;
    return trace * 4 + cell;
}
