#include <stddef.h>
#include <stdint.h>

uint64_t c_word(uint64_t x) {
    uint64_t t = (x ^ (x >> 7)) & UINT64_C(0x00AA00AA00AA00AA);
    x ^= t ^ (t << 7);
    t = (x ^ (x >> 14)) & UINT64_C(0x0000CCCC0000CCCC);
    x ^= t ^ (t << 14);
    t = (x ^ (x >> 28)) & UINT64_C(0x00000000F0F0F0F0);
    return x ^ t ^ (t << 28);
}

void c_words(const uint64_t *restrict src, uint64_t *restrict dst, size_t n) {
    for (size_t i = 0; i < n; ++i)
        dst[i] = c_word(src[i]);
}
