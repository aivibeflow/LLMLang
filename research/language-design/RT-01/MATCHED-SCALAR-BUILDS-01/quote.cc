#include <algorithm>
#include <cstdint>

#ifndef STANDARD_REBATE
#error "Define the ordinary rebate in cents"
#endif

extern "C" std::int64_t llmlang_c_t04_rebate(std::int64_t gross, bool member) {
    const std::int64_t ordinary = gross >= 1000 ? STANDARD_REBATE : 0;
    if (!member) {
        return ordinary;
    }
    return std::max(ordinary, std::min<std::int64_t>(gross / 12, 250));
}

extern "C" std::int64_t llmlang_c_t04_quote(std::int64_t unit, std::int64_t quantity, bool member) {
    const std::int64_t gross = unit * quantity;
    return gross - llmlang_c_t04_rebate(gross, member);
}
