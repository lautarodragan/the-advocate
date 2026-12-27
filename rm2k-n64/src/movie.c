/* PlayMovie: Cinepak, a picture of 4 by 4 blocks, each a word or four of two
 * books of 256 that come with it, and what does not change is not said. The
 * CPU turns the books into the screen's colours and copies. Its sound is a
 * recording: song.c's, which it takes the channels of. */
#include "db.h"
#include <malloc.h>
typedef struct { char magic[4]; uint16_t w, h; uint32_t n, us; } movie_t;
typedef struct { uint16_t p[4]; } word_t;              /* two by two, in the screen's colours */
static word_t (*v1)[256], (*v4)[256]; static uint16_t *pic; static int W, H; static surface_t shown; static int mx, my, mw, mh;
#define U16(p) ((p)[0] << 8 | (p)[1])
#define U24(p) ((p)[0] << 16 | (p)[1] << 8 | (p)[2])
static inline int top5(int v) { return v < 0 ? 0 : v > 255 ? 31 : v >> 3; }
static void book(word_t *to, const uint8_t *p, const uint8_t *end, bool some, bool grey) {
    int z = grey ? 4 : 6; uint32_t flags = 0; int left = 0;
    for (int i = 0; i < 256; i++) {
        if (some) { if (!left) { if (p + 4 > end) return; flags = U16(p) << 16 | U16(p + 2); p += 4; left = 32; } left--; bool on = flags >> 31; flags <<= 1; if (!on) continue; }
        if (p + z > end) return; int u = grey ? 0 : (int8_t)p[4], v = grey ? 0 : (int8_t)p[5];
        for (int k = 0; k < 4; k++) { int y = p[k]; to[i].p[k] = top5(y + 2 * v) << 11 | top5(y - u / 2 - v) << 6 | top5(y + 2 * u) << 1 | 1; } p += z;
    }
}
static inline void put1(uint16_t *d, const word_t *w) {       /* one word, each of its four twice as big */
    for (int j = 0; j < 4; j++, d += W) { const uint16_t *q = &w->p[j & 2]; d[0] = d[1] = q[0]; d[2] = d[3] = q[1]; }
}
static inline void put4(uint16_t *d, const word_t *a, const word_t *b, const word_t *c, const word_t *e) {
    for (int j = 0; j < 2; j++, d += W) { d[0] = a->p[2 * j]; d[1] = a->p[2 * j + 1]; d[2] = b->p[2 * j]; d[3] = b->p[2 * j + 1]; }
    for (int j = 0; j < 2; j++, d += W) { d[0] = c->p[2 * j]; d[1] = c->p[2 * j + 1]; d[2] = e->p[2 * j]; d[3] = e->p[2 * j + 1]; }
}
static void blocks(int s, const uint8_t *p, const uint8_t *end, int id, int x1, int y1, int x2, int y2) {
    uint32_t flags = 0; int left = 0;
#define BIT() ({ if (!left) { if (p + 4 > end) return; flags = U16(p) << 16 | U16(p + 2); p += 4; left = 32; } left--; bool on_ = flags >> 31; flags <<= 1; on_; })
    for (int y = y1; y < y2; y += 4) for (int x = x1; x < x2; x += 4) {
        if (id == 0x31 && !BIT()) continue; uint16_t *d = pic + y * W + x;
        if (id != 0x32 && BIT()) { if (p + 4 > end) return; put4(d, &v4[s][p[0]], &v4[s][p[1]], &v4[s][p[2]], &v4[s][p[3]]); p += 4; }
        else { if (p >= end) return; put1(d, &v1[s][*p++]); }
    }
}
#define STRIPS 16
static void picture(const uint8_t *p, int size) {
    const uint8_t *end = p + size; if (size < 10) return; int flags = p[0], strips = MIN(STRIPS, U16(p + 8)), y0 = 0; p += 10;
    for (int s = 0; s < strips && p + 12 <= end; s++) {
        int z = U16(p + 2), y1 = U16(p + 4), x1 = U16(p + 6), y2 = U16(p + 8), x2 = U16(p + 10); const uint8_t *last = MIN(end, p + z); if (z < 12) return; if (!y1) { y1 = y0; y2 += y0; }
        if (s && !(flags & 1)) { memcpy(v1[s], v1[s - 1], sizeof *v1); memcpy(v4[s], v4[s - 1], sizeof *v4); }
        x2 = MIN(x2, W); y2 = MIN(y2, H); y0 = y2; p += 12;
        while (p + 4 <= last) {
            int id = p[0], n = U24(p + 1); const uint8_t *q = p + 4, *stop = MIN(last, p + n); if (n < 4) return;
            if (id >= 0x20 && id <= 0x27) book(id & 2 ? v1[s] : v4[s], q, stop, id & 1, id & 4); else if (id >= 0x30 && id <= 0x32) blocks(s, q, stop, id, x1, y1, x2, y2);
            p += n;
        }
        p = last;
    }
}
static void draw(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); rdpq_set_mode_standard(); rdpq_mode_filter(mw == W && mh == H ? FILTER_POINT : FILTER_BILINEAR); rdpq_tex_blit(&shown, mx, my, &(rdpq_blitparms_t){.scale_x = (float)mw / W, .scale_y = (float)mh / H}); }
void movie_play(int n, int x, int y, int w, int h) {
    char name[24]; snprintf(name, sizeof name, "movie%02d.bin", n); uint32_t rom = n < 0 ? 0 : dfs_rom_addr(name); if (!rom || dfs_rom_size(name) <= 0) { missing("movie", n); return; }
    extern void screen_rest(void), song_film(const char *name); movie_t m __attribute__((aligned(16))); data_cache_hit_writeback_invalidate(&m, 16); dma_read(&m, rom, 16); rom &= 0x1fffffff;
    screen_rest(); W = m.w; H = m.h; mx = x; my = y; mw = w > 0 ? w : W; mh = h > 0 ? h : H; int cap = 65536; uint32_t (*at)[2] = memalign(16, (m.n * 8 + 15) & ~15); uint8_t *buf = memalign(16, cap); pic = memalign(64, W * H * 2); v1 = malloc(STRIPS * sizeof *v1); v4 = malloc(STRIPS * sizeof *v4);
    if (!at || !buf || !pic || !v1 || !v4) { debugf("TIGHT movie %d: does not fit\n", n); goto done; }
    memset(pic, 0, W * H * 2); data_cache_hit_writeback_invalidate(at, (m.n * 8 + 15) & ~15); dma_read(at, rom + 16, m.n * 8); shown = surface_make_linear(pic, FMT_RGBA16, W, H);
#ifdef PLAY
    extern volatile int play_screen; play_screen = 5;
#endif
    snprintf(name, sizeof name, "movie%02d.rec", n); song_film(name); uint32_t began = get_ticks(); int late = 0;
    for (int i = 0; i < (int)m.n; i++) {
        int z = MIN(cap, (int)at[i][1]); data_cache_hit_writeback_invalidate(buf, (z + 15) & ~15); dma_read(buf, rom + at[i][0], (z + 1) & ~1);
        rspq_wait(); uint32_t t0 = get_ticks(); picture(buf, z); data_cache_hit_writeback(pic, W * H * 2);
#ifdef LOG
        static float took; took = took * .9f + .1f * TICKS_TO_US(TICKS_DISTANCE(t0, get_ticks())) / 1000; if (i % 150 == 0) debugf("MOVING %d of %d, %d late, at %d ms, %.1f ms a picture\n", i, (int)m.n, late, (int)(TICKS_TO_US((int64_t)TICKS_DISTANCE(began, get_ticks())) / 1000), took);
#else
        (void)t0;
#endif
        /* A picture that is late is read, since the next ones build on it, and not shown. */
        int64_t now = TICKS_TO_US((int64_t)TICKS_DISTANCE(began, get_ticks())), due = (int64_t)i * m.us; if (now > due + (int64_t)m.us && i + 1 < (int)m.n) { late++; sound_update(); continue; }
        do { present(draw); now = TICKS_TO_US((int64_t)TICKS_DISTANCE(began, get_ticks())); } while (now < due + (int64_t)m.us); if (pressed.b || pressed.start) break;
    }
#ifdef LOG
    debugf("MOVIE %d: %d pictures, %d not shown\n", n, (int)m.n, late);
#endif
    song_film(NULL);
#ifdef PLAY
    play_screen = 0;
#endif
done: rspq_wait(); free(at); free(buf); free(pic); free(v1); free(v4); pic = NULL; pressed = (joypad_buttons_t){0};
}
