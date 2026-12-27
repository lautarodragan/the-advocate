/* What goes between two maps besides a fade: RM2k's transitions 7 to 17, 41 frames each, over a still of the screen. Those left out, and a
 * console with no room for the still, fade. */
#include "rm2k.h"
#include <malloc.h>
void present(void (*draw)(void));
void (*shown_by)(void) = screen_draw;                 /* whose picture it is: the map's, or a fight's */
static surface_t still, few; static int kind, step, off_by[41]; static bool in;
static void piece(int s, int t, int w, int h, int x, int y, float sx, float sy) { if (w > 0 && h > 0) rdpq_tex_blit(&still, x, y, &(rdpq_blitparms_t){.s0 = s, .t0 = t, .width = w, .height = h, .scale_x = sx, .scale_y = sy}); }
/* Where the zoom starts and how much it takes, along one side of `n` with the hero at `at`: RM2k's, which keeps inside the picture. */
static void zoom(int n, int at, int k, float *from, float *size) {
    int lo = n / 4, hi = n * 3 / 4, pos = MAX(lo, MIN(at, hi)) * k / 40, len = n * (40 - k) / 40, edge = at < lo ? 40 * at / lo - 40 : at > hi ? 40 * (at - hi) / (n - hi) : 0;
    if (edge && k > 0) { int e = abs(edge), fp = pos * e / k, fs = n * (40 - e) / 40; pos += k < e ? (edge > 0) * (n - len) - pos : edge > 0 ? n - fp - fs : -fp; }
    *from = MAX(0, pos); *size = MAX(1, len);
}
static void draw(void) {
    int k = in ? 40 - step : step;                   /* how far from the whole picture */
    rdpq_clear(RGBA32(0, 0, 0, 255)); rdpq_set_mode_standard(); rdpq_mode_filter(FILTER_POINT);
    switch (kind) {
    case 7: if (!in) { int x = SW / 2 * k / 40, y = SH / 2 * k / 40; piece(x, y, SW - 2 * x, SH - 2 * y, x, y, 1, 1); }
        else { int x = SW / 2 * step / 40, y = SH / 2 * step / 40; piece(0, 0, SW, y, 0, 0, 1, 1); piece(0, SH - y, SW, y, 0, SH - y, 1, 1); piece(0, y, x, SH - 2 * y, 0, y, 1, 1); piece(SW - x, y, x, SH - 2 * y, SW - x, y, 1, 1); } break;
    case 8: if (in) { int x = SW / 2 * k / 40, y = SH / 2 * k / 40; piece(x, y, SW - 2 * x, SH - 2 * y, x, y, 1, 1); }
        else { int x = SW / 2 * (40 - k) / 40, y = SH / 2 * (40 - k) / 40; piece(0, 0, SW, y, 0, 0, 1, 1); piece(0, SH - y, SW, y, 0, SH - y, 1, 1); piece(0, y, x, SH - 2 * y, 0, y, 1, 1); piece(SW - x, y, x, SH - 2 * y, SW - x, y, 1, 1); } break;
    case 9: case 10: { int y = SH * k / 40 * ((kind == 9) != in ? -1 : 1); piece(0, MAX(0, -y), SW, SH - abs(y), 0, MAX(0, y), 1, 1); break; }
    case 11: case 12: { int x = SW * k / 40 * ((kind == 11) != in ? -1 : 1); piece(MAX(0, -x), 0, SW - abs(x), SH, MAX(0, x), 0, 1, 1); break; }
    case 16: { float x, y, w, h; int z = MIN(k, 39); extern int hero_sx, hero_sy; bool map_ = shown_by == screen_draw; zoom(SW, map_ ? hero_sx : SW / 2, z, &x, &w); zoom(SH, map_ ? hero_sy : SH / 2, z, &y, &h); int s = x, t = y, a = MIN(SW - s, (int)w), b = MIN(SH - t, (int)h); piece(s, t, a, b, 0, 0, (float)SW / a, (float)SH / b); break; }
    case 13: case 14: case 15: { int x = kind == 13 ? 0 : SW / 2 * k / 40, y = kind == 14 ? 0 : SH / 2 * k / 40; for (int i = 0; i < 4; i++) piece(i & 1 ? SW / 2 : 0, i & 2 ? SH / 2 : 0, SW / 2, SH / 2, i & 1 ? SW / 2 + x : -x, i & 2 ? SH / 2 + y : -y, 1, 1); break; }   /* in halves or quarters, that go apart or come together */
    case 17: { int m = k + 1, off = m / 2, r = off_by[k]; if (m == 1) { piece(0, 0, SW, SH, 0, 0, 1, 1); break; }
        int w = (SW + r + off) / m + 1, h = (SH + r + off) / m + 1; w = MIN(w, 176); h = MIN(h, 136); rspq_wait(); uint16_t *to = few.buffer; const uint16_t *from = still.buffer;
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) to[y * 176 + x] = from[MAX(0, MIN(SH - 1, y * m - off)) * SW + MAX(0, MIN(SW - 1, x * m - off))];
        data_cache_hit_writeback(to, 176 * 136 * 2); rdpq_tex_blit(&few, -off - r, -off - r, &(rdpq_blitparms_t){.width = w, .height = h, .scale_x = m, .scale_y = m}); break; }
    }
    if (numbers) { extern const char *stamp; rdpq_text_print(NULL, 1, 24, 64, stamp); }
}
/* The screen as it is, with no fade over it, into `still`; and then the effect. False if it has to fade. */
bool shift(int which, bool comes_in) {
    if (!(which >= 7 && which <= 17)) return false;
    uint16_t *a = memalign(64, SW * SH * 2), *b = which == 17 ? memalign(64, 176 * 136 * 2) : NULL; if (!a || (which == 17 && !b)) { free(a); free(b); return false; }
    kind = which; in = comes_in; still = surface_make_linear(a, FMT_RGBA16, SW, SH); few = surface_make_linear(b, FMT_RGBA16, 176, 136); for (int i = 0; i < 41; i++) off_by[i] = rand() % (i + 1);
    data_cache_hit_writeback_invalidate(a, SW * SH * 2); int was = fade; fade = 0; rdpq_attach(&still, NULL); shown_by(); rdpq_detach_wait(); fade = was; data_cache_hit_invalidate(a, SW * SH * 2);
#ifdef LOG
    { uint32_t sum = 0; for (int i = 0; i < SW * SH; i += 97) sum += a[i]; debugf("SHIFT %d %s map %d at %p sum %lu some %04x %04x %04x\n", which, in ? "in" : "out", map->id, a, sum, a[5000], a[40000], a[70000]); }
#endif
    for (step = 0; step < 41; step++) {
        present(draw); }
    rspq_wait(); free(a); free(b); fade = fade_to = in ? 0 : 255; return true;
}
