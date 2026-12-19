#ifndef INCREMENT
#error INCREMENT must be defined for the selected provider
#endif

/* Add the selected fixture increment; the caller oracle supplies inputs -16 through 16. */
int adjustment(int value) {
    return value + INCREMENT;
}
