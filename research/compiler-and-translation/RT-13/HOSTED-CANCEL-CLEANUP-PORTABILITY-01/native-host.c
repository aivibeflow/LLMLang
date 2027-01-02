#include <stdio.h>
#include <stdlib.h>

extern int run_case(int mutant);

static unsigned char *objects[3];
static int phase, release_mask, write_fail, cancelled;
static int timeline[20][4], used;

static void record(int operation, int item, int status, int byte)
{
    if (used >= 20)
        abort();
    timeline[used][0] = operation;
    timeline[used][1] = item;
    timeline[used][2] = status;
    timeline[used++][3] = byte;
}

static void request_at(int position)
{
    if (phase == position) {
        cancelled = 1;
        record(1, position, 0, 0);
    }
}

int fixture_cancelled(void)
{
    record(2, 0, cancelled, 0);
    return cancelled;
}

int fixture_acquire(int role)
{
    if (role < 1 || role > 2 || objects[role] != NULL)
        abort();
    objects[role] = malloc(2);
    if (objects[role] == NULL)
        return 0;
    objects[role][0] = (unsigned char)(40 + role);
    objects[role][1] = 0;
    record(3, role, 1, objects[role][0]);
    if (role == 1)
        request_at(2);
    return role;
}

int fixture_write(int role, int payload)
{
    if (role != 2 || objects[role] == NULL || payload != 7)
        abort();
    objects[role][1] = (unsigned char)payload;
    record(4, role, !write_fail, objects[role][1]);
    request_at(3);
    return !write_fail;
}

static int release_object(int role, int retry)
{
    if (role < 1 || role > 2 || objects[role] == NULL)
        abort();
    int ok = retry || !(release_mask & (1 << (role - 1)));
    record(retry ? 6 : 5, role, ok, objects[role][1]);
    if (ok) {
        free(objects[role]);
        objects[role] = NULL;
    }
    if (!retry && role == 2)
        request_at(4);
    return ok;
}

#ifndef OMIT_REQUIRED_RELEASE
int fixture_release(int role)
{
    return release_object(role, 0);
}
#endif

int main(void)
{
    int variant;
    while (scanf("%d %d %d %d", &phase, &release_mask, &write_fail, &variant) == 4) {
        if (phase < 0 || phase > 4 || release_mask < 0 || release_mask > 3 ||
            write_fail < 0 || write_fail > 1 || variant < 0 || variant > 1)
            return 2;
        used = cancelled = 0;
        request_at(1);
        int status = run_case(variant);
        printf("{\"input\":[%d,%d,%d,%d],\"primary\":%d,\"cleanup\":%d,\"retained\":[",
               phase, release_mask, write_fail, variant, status / 4, status % 4);
        int separator = 0;
        for (int role = 1; role <= 2; ++role) {
            if (objects[role] != NULL) {
                printf("%s[%d,%d,%d]", separator ? "," : "", role, objects[role][0], objects[role][1]);
                separator = 1;
                release_object(role, 1);
            }
        }
        printf("],\"events\":[");
        for (int i = 0; i < used; ++i)
            printf("%s[%d,%d,%d,%d]", i ? "," : "", timeline[i][0], timeline[i][1], timeline[i][2], timeline[i][3]);
        printf("],\"remaining_after_retry\":%d}\n", (objects[1] != NULL) + (objects[2] != NULL));
    }
    return feof(stdin) && !ferror(stdout) ? 0 : 3;
}
