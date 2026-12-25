#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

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

void c_planes(const uint8_t *restrict src, uint8_t *restrict dst,
              size_t n, size_t width, bool inverse) {
    const size_t groups = n / 8;
    const size_t read_step = inverse ? groups : width;
    const size_t write_step = inverse ? width : groups;
    for (size_t j = 0; j < width; ++j) {
        for (size_t q = 0; q < groups; ++q) {
            const size_t element = 8 * q * width + j;
            const size_t plane = j * n + q;
            const size_t first = inverse ? plane : element;
            const size_t last = inverse ? element : plane;
            uint64_t x = 0;
            for (size_t r = 0; r < 8; ++r)
                x |= (uint64_t)src[first + r * read_step] << (8 * r);
            uint64_t y = c_word(x);
            for (size_t k = 0; k < 8; ++k)
                dst[last + k * write_step] = (uint8_t)(y >> (8 * k));
        }
    }
}
