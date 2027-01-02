#pragma STDC FENV_ACCESS ON

__attribute__((noinline)) double add_runtime(double left, double right) {
    return left + right;
}
