/* A recorded song: IMA ADPCM, half a byte a sample, in the blocks a WAV has
 * them in. The CPU undoes it, for next to nothing. libdragon's own codecs are
 * for the sound chip, which reads tables of theirs the CPU still keeps in its
 * cache: on a console that is noise as loud as it can be. */
#include "rm2k.h"
#include <math.h>
#define BLOCK 1024
typedef struct { uint32_t rom; int len, sides, per; } record_t; static record_t r[4]; static int turn;   /* some, since one goes out as the next is opened */
static uint8_t block[BLOCK] __attribute__((aligned(16)));
static const int16_t steps[89] = {7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767};
static const int8_t moves[8] = {-1, -1, -1, -1, 2, 4, 6, 8};
/* One side of a block from its sample `from` on: a sample and a step to start with, and then eight samples of each side by turns. */
static void side(int k, int from, int n, int16_t *to, int sides) {
    const uint8_t *h = block + 4 * k; int v = (int16_t)(h[0] | h[1] << 8), at = MIN(88, h[2]), end = from + n;
    if (!from) { *to = v; to += sides; }
    const uint8_t *p = block + 4 * sides + 4 * k;
    for (int i = 1; i < end; i++) {
        int j = i - 1, c = p[(j >> 3) * 4 * sides + (j >> 1 & 3)] >> (j & 1) * 4 & 15, s = steps[at], d = s >> 3; if (c & 4) d += s; if (c & 2) d += s >> 1; if (c & 1) d += s >> 2;
        v += c & 8 ? -d : d; v = v > 32767 ? 32767 : v < -32768 ? -32768 : v; at += moves[c & 7]; at = at < 0 ? 0 : at > 88 ? 88 : at; if (i >= from) { *to = v; to += sides; }
    }
}
static void read_(void *ctx, samplebuffer_t *sb, int pos, int n, bool seek) {
    const record_t *r = ctx;
    while (n > 0 && pos < r->len) {
        int b = pos / r->per, from = pos % r->per, many = MIN(r->per - from, r->len - pos); int16_t *to = samplebuffer_append(sb, many);
        data_cache_hit_invalidate(block, BLOCK);     /* dma_read leaves the cache as it was: what is kept of the block before would be heard */
        dma_read(block, r->rom + b * BLOCK, BLOCK); for (int k = 0; k < r->sides; k++) side(k, from, many, to + k, r->sides); pos += many; n -= many;
    }
}
bool record_open(waveform_t *w, const char *name, bool loops) {
    struct { char magic[4]; uint32_t rate, sides, len; } h __attribute__((aligned(16))); uint32_t rom = dfs_rom_size(name) > 0 ? dfs_rom_addr(name) & 0x1fffffff : 0; if (!rom) return false;
    data_cache_hit_writeback_invalidate(&h, 16); dma_read(&h, rom, 16); record_t *q = &r[turn = (turn + 1) & 3]; *q = (record_t){rom + 16, h.len & ~1, h.sides, (BLOCK - 4 * h.sides) * 2 / h.sides + 1};
    float rate = audio_get_frequency(); if (fabsf(rate - h.rate) > rate * .001f) rate = h.rate;   /* asked for 32000 the console gives 32006: sample by sample then, and nothing to draw between them */
    *w = (waveform_t){.name = "recording", .bits = 16, .channels = q->sides, .frequency = rate, .len = q->len, .loop_len = loops ? q->len : 0, .read = read_, .ctx = q}; return true;
}
