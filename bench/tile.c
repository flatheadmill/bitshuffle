// Port of the portable Blood tile, not part of the stock C library.
// Use memcpy for vector loads and stores: the caller supplies bytes,
// not aligned arrays of vectors.
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

typedef uint8_t Row __attribute__((vector_size(16)));

static inline void pair(Row *a, Row *b, bool inverse) {
    Row x = *a, y = *b;
    if (inverse) {
        *a = __builtin_shufflevector(x, y, 0,16,1,17,2,18,3,19,4,20,5,21,6,22,7,23);
        *b = __builtin_shufflevector(x, y, 8,24,9,25,10,26,11,27,12,28,13,29,14,30,15,31);
    } else {
        *a = __builtin_shufflevector(x, y, 0,2,4,6,8,10,12,14,16,18,20,22,24,26,28,30);
        *b = __builtin_shufflevector(x, y, 1,3,5,7,9,11,13,15,17,19,21,23,25,27,29,31);
    }
}

static inline void channels(Row v[8], bool inverse) {
    for (int i = 0; i < 4; ++i) {
        if (inverse)
            pair(&v[i], &v[i + 4], true);
        else
            pair(&v[2*i], &v[2*i + 1], false);
    }
    for (int i = 0; i < 4; ++i) {
        int k = 4*(i/2) + i%2;
        pair(&v[k], &v[k + 2], inverse);
    }
    for (int i = 0; i < 4; ++i) {
        if (inverse)
            pair(&v[2*i], &v[2*i + 1], true);
        else
            pair(&v[i], &v[i + 4], false);
    }
}

static inline void exchange(Row v[8], int i, int d, uint8_t mask) {
    Row a = v[i], b = v[i + d];
    v[i] = (a & (uint8_t)~mask) | ((b << d) & mask);
    v[i + d] = (b & mask) | ((a >> d) & (uint8_t)~mask);
}

// Separate or reassemble bytes. Only the transfer between a byte
// channel and its eight final planes needs the bit exchanges.
static inline void step(const uint8_t *src, uint8_t *dst, size_t stride,
                        bool inverse, bool bits) {
    Row v[8];
    for (size_t i = 0; i < 8; ++i)
        memcpy(&v[i], src + i*(inverse ? stride : 16), 16);
    if (!inverse)
        channels(v, false);
    if (bits) {
        for (int i = 0; i < 4; ++i) exchange(v, i*2, 1, 0xaa);
        for (int i = 0; i < 4; ++i) exchange(v, 4*(i/2) + i%2, 2, 0xcc);
        for (int i = 0; i < 4; ++i) exchange(v, i, 4, 0xf0);
    }
    if (inverse)
        channels(v, true);
    for (size_t i = 0; i < 8; ++i)
        memcpy(dst + i*(inverse ? 16 : stride), &v[i], 16);
}

// n >= 128, n % 8 == 0, width in {1, 8}, disjoint n*width byte buffers.
void c_tile(const uint8_t *restrict src, uint8_t *restrict dst,
            size_t n, size_t width, bool inverse) {
    uint8_t tmp[1024];
    for (size_t t = 0; t < n; t += 128) {
        size_t e = t < n - 128 ? t : n - 128;
        if (width == 1) {
            if (inverse)
                step(src + e/8, dst + e, n/8, true, true);
            else
                step(src + e, dst + e/8, n/8, false, true);
        } else if (inverse) {
            for (size_t j = 0; j < 8; ++j)
                step(src + j*n + e/8, tmp + j*128, n/8, true, true);
            for (size_t i = 0; i < 8; ++i)
                step(tmp + 16*i, dst + 8*e + 128*i, 128, true, false);
        } else {
            for (size_t i = 0; i < 8; ++i)
                step(src + 8*e + 128*i, tmp + 16*i, 128, false, false);
            for (size_t j = 0; j < 8; ++j)
                step(tmp + j*128, dst + j*n + e/8, n/8, false, true);
        }
    }
}
