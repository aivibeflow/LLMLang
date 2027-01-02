/* Compile with the generated C header and TRANSFER_RESULT set to its result tag. */
#include <inttypes.h>
#include <signal.h>
#include <stdbool.h>
#include <stdio.h>

static bool parse_decimal(const char *text, uint64_t *value)
{
    if (!*text)
        return false;
    *value = 0;
    for (; *text; ++text) {
        if (*text < '0' || *text > '9')
            return false;
        uint64_t digit = (uint64_t)(*text - '0');
        if (*value > (UINT64_MAX - digit) / 10)
            return false;
        *value = *value * 10 + digit;
    }
    return true;
}

int main(int argc, char **argv)
{
    if (signal(SIGPIPE, SIG_IGN) == SIG_ERR)
        return 2;

    uint64_t source, destination, amount;
    if (argc != 4 || !parse_decimal(argv[1], &source) ||
        !parse_decimal(argv[2], &destination) ||
        !parse_decimal(argv[3], &amount) || amount == 0) {
        fputs("invalid input\n", stderr);
        return 2;
    }

    struct TRANSFER_RESULT result =
        llmlang_c_managed_transfer(source, destination, amount, false);
    const char *label;
    switch (result.llmlang_field_status) {
    case 0:
        label = "committed";
        break;
    case 1:
        label = "insufficient funds";
        break;
    case 3:
        label = "balance overflow";
        break;
    default:
        fputs("internal consistency error\n", stderr);
        return 2;
    }
    if (printf("%s %" PRIu64 " %" PRIu64 " %" PRIi64 "\n", label,
               result.llmlang_field_source, result.llmlang_field_destination,
               result.llmlang_field_entries) < 0 || fflush(stdout) != 0)
        return 2;
    return result.llmlang_field_status == 0 ? 0 : 1;
}
