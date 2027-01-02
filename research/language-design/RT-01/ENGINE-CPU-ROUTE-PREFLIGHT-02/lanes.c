#include <immintrin.h>
#include <stdio.h>

int main(void) {
    __m512bh ones = (__m512bh)_mm512_set1_epi16(0x3f80);
    __m512i bytes = _mm512_set1_epi8(1);
    float f[16];
    int i[16];
    _mm512_storeu_ps(f, _mm512_dpbf16_ps(_mm512_setzero_ps(), ones, ones));
    _mm512_storeu_si512(i, _mm512_dpbusd_epi32(_mm512_setzero_si512(), bytes, bytes));
    int bad = 0;
    for (int n = 0; n < 16; ++n) {
        printf("%a %d\n", f[n], i[n]);
        bad |= f[n] != 2 || i[n] != 4;
    }
    return bad;
}
