/* The files off the cartridge, whole and undone, with the sound looked after on
 * the way. libdragon's own reader does each in one go, and a panorama of a
 * single colour took it a sixth of a second, which is all the sound there is
 * ahead. What it is undone from is LZ4, as `mkasset -c 1` leaves it: it comes in
 * at the end of the room it is undone in, a piece on its way as the one before
 * is read. */
#include "rm2k.h"
#include <malloc.h>
#define PIECE 32768                                  /* some six thousandths of a second off the cartridge */
#define EACH 24576                                   /* bytes undone between two looks at the sound */
typedef uint64_t __attribute__((aligned(1), may_alias)) any64;
static const uint8_t *there, *coming, *last; static uint32_t rom;   /* what has come, up to where the piece on its way goes, and the end */
static void next_piece(void) {
    assertf(there < last, "a file goes on past its end"); dma_wait(); there = coming; if (there >= last) return;
    int n = PIECE - ((uint32_t)there & 15); if (n > last - there) n = last - there;   /* up to a line of the cache: one half come would be kept so */
    dma_read_async((void *)there, rom, n); rom += n; coming = there + n;
}
#define NEED(p) while (__builtin_expect((p) > there, 0)) next_piece()
/* A line of the cache that is to be written whole need not be brought from the
 * memory first. Those from `to` on, up to `until`, which are neither to be read
 * nor past the end. */
#define LINES(until) do { if (line < to) line = (uint8_t *)(((uint32_t)to + 15) & ~15); const uint8_t *u_ = (until); if (u_ > in) u_ = in; if (u_ > end) u_ = end; for (; line + 16 <= u_; line += 16) asm volatile("cache 0xd, (%0)" : : "r"(line) : "memory"); } while (0)
/* Forwards, eight at a time and not one past the end: what is after may be still to be read. */
static inline void copy(uint8_t *to, const uint8_t *p, int n) { for (; n >= 8; n -= 8, to += 8, p += 8) *(any64 *)to = *(const any64 *)p; while (n-- > 0) *to++ = *p++; }
static void again(uint8_t *to, int back, int n) {    /* what is `back` before, over and over if it is nearer than it is long */
    const uint8_t *p = to - back; if (back >= 8) { copy(to, p, n); return; }
    if (back == 1 || back == 2 || back == 4) { uint64_t v = 0; for (int i = 0; i < 8; i++) v = v << 8 | p[i % back]; for (; n >= 8; n -= 8, to += 8) *(any64 *)to = v; for (int i = 0; i < n; i++) to[i] = v >> (56 - 8 * i); return; }
    while (n-- > 0) *to++ = *p++;
}
__attribute__((optimize("O3"))) static bool undo(const uint8_t *in, uint8_t *to, int size) {
    uint8_t *end = to + size, *look = to + EACH, *line = to;
#define MORE(n) do { int b_; do { NEED(in + 1); b_ = *in++; n += b_; } while (b_ == 255); } while (0)
    while (in < last) {
        LINES(to + 48); NEED(in + 1); int token = *in++, n = token >> 4; if (n == 15) MORE(n);
        /* Almost all are a few bytes: as many as a few may be at once, where what
         * goes over is written again and nothing to be read is under it. */
        if (n < 15 && to + 16 <= in && in + 16 <= there) { ((any64 *)to)[0] = ((const any64 *)in)[0]; if (n > 8) ((any64 *)to)[1] = ((const any64 *)in)[1]; to += n; in += n; n = 0; }
        if (n > end - to) return false;
        while (n > 0) { int k = MIN(n, EACH); NEED(in + k); LINES(to + k); copy(to, in, k); to += k; in += k; n -= k; if (to >= look) { sound_update(); look = to + EACH; } }
        if (in >= last) break;
        NEED(in + 2); int back = in[0] | in[1] << 8; in += 2; n = token & 15; if (n == 15) MORE(n); n += 4;
        if (n > end - to || !back) return false;
        if (n <= 24 && back >= 8 && to + 24 <= in) { const any64 *p = (const any64 *)(to - back); any64 *q = (any64 *)to; q[0] = p[0]; if (n > 8) { q[1] = p[1]; if (n > 16) q[2] = p[2]; } to += n; if (to >= look) { sound_update(); look = to + EACH; } continue; }
        while (n > 0) { int k = MIN(n, EACH); LINES(to + k); again(to, back, k); to += k; n -= k; if (to >= look) { sound_update(); look = to + EACH; } }
    }
    return to == end;
}
/* `h`: the first bytes of the file. NULL, with its size, if there is no room. */
void *unpack(const char *name, uint32_t at, int long_, const uint32_t *h, int *size) {
    bool packed = h[0] >> 8 == 0x444341; int cmp = packed ? h[2] : long_, all = packed ? h[3] : long_, room = packed ? (all + h[4] + 1) & ~1 : all; *size = all;
    assertf(!packed || ((h[0] & 255) == '3' && h[1] >> 16 == 1), "a file that is not LZ4, at %08lx: pack.sh packs with mkasset -c 1", at);
    uint8_t *p = memalign(32, (room + 95) & ~31); if (!p) return NULL;   /* the library stops the console if there is none */
    if (all <= 2 * EACH) { free(p); return asset_load(name, size); }     /* done before the sound is to be looked after: and the library's is faster */
    data_cache_hit_writeback_invalidate(p, (room + 63) & ~31);
    uint8_t *in = p + room - ((cmp + 1) & ~1); if (!packed) in = p;
    rom = at + (packed ? 20 : 0); there = coming = in; last = in + cmp; next_piece();
    if (!packed) { while (there < last) { next_piece(); sound_update(); } return p; }
    bool good = undo(in, p, all); dma_wait(); assertf(good, "a file that cannot be undone, at %08lx", at);
    uint8_t *q = realloc(p, all); return q ? q : p;
}
