#include "rm2k.h"
static uint16_t *sheet[2]; static int cur, now_skin = -1; static image_t *skin; static uint16_t pal[256]; static const uint8_t *font; int ui_top, ui_bottom;
static uint16_t *other; static int other_w;           /* where else to paint a word */
static uint16_t *on(int x, int y) { return other ? other + y * other_w + x : sheet[cur] + y * SW + x; }
void ui_init(void) {
    int n; for (int i = 0; i < 2; i++) { sheet[i] = malloc_uncached(SW * SH * 2); memset(sheet[i], 0, SW * SH * 2); }
    font = load("font.bin", 0, &n); ui_skin(sys->skin);
}
int ui_skin_now(void) { return now_skin; }
void ui_skin(int n) {
    if (n < 0 || n == now_skin) return;
    int size; image_t *i = load("sys%03d.img", n, &size); if (!i) return;
    free(skin); skin = i; now_skin = n;
    for (int k = 0; k < 256; k++) pal[k] = (i->pal[3 * k] >> 3) << 11 | (i->pal[3 * k + 1] >> 3) << 6 | (i->pal[3 * k + 2] >> 3) << 1 | 1;
}
/* What is painted between these two is seen whole, and not while it is. */
void ui_begin(void) { rspq_wait(); cur ^= 1; ui_clear(); }
void ui_end(void) {}
void ui_clear(void) { memset(sheet[cur], 0, SW * SH * 2); ui_top = SH; ui_bottom = 0; }
static int from;                                     /* where in it a tiled piece begins */
static void part(int x, int y, int w, int h, int sx, int sy, int sw, int sh, bool keyed) {  /* tiled */
    for (int j = 0; j < h; j++) {
        if (y + j < 0 || y + j >= SH) continue;
        const uint8_t *s = skin->pix + (sy + (j + from) % sh) * skin->stride + sx; uint16_t *d = on(x, y + j);
        int a = MAX(0, -x), b = MIN(w, SW - x);
        for (int i = a, q = (a + from) % sw; i < b; i++) { int k = s[q]; if (k || !keyed) d[i] = pal[k]; if (++q == sw) q = 0; }   /* a division for each took more than a frame for a window */
    }
}
static void frame(int x, int y, int w, int h, int sx) {
    from = 8;                                        /* RM2k's sides begin by the middle of the drawing */
    part(x + 8, y, w - 16, 8, sx + 8, 0, 16, 8, true); part(x + 8, y + h - 8, w - 16, 8, sx + 8, 24, 16, 8, true);
    if (h > 16) { part(x, y + 8, 8, h - 16, sx, 8, 8, 16, true); part(x + w - 8, y + 8, 8, h - 16, sx + 24, 8, 8, 16, true); }
    part(x, y, 8, 8, sx, 0, 8, 8, true); part(x + w - 8, y, 8, 8, sx + 24, 0, 8, 8, true); part(x, y + h - 8, 8, 8, sx, 24, 8, 8, true); part(x + w - 8, y + h - 8, 8, 8, sx + 24, 24, 8, 8, true);
    from = 0;
}
typedef uint64_t __attribute__((may_alias)) four_t;   /* pixels */
void ui_window(int x, int y, int w, int h) {
    ui_top = MIN(ui_top, y); ui_bottom = MAX(ui_bottom, y + h);
    if (sys->stretch) {                              /* two and a half rows, or so, are alike: each is made once, in the cache, and goes four pixels at a time */
        static uint8_t from_[SW]; static int wide; static uint16_t row[SW] __attribute__((aligned(8))); if (w != wide && w <= SW) { wide = w; for (int i = 0; i < w; i++) from_[i] = i * 32 / w; }
        for (int j = 0, was = -1; j < h; j++) {
            int k = j * 32 / h; if (k != was) { was = k; const uint8_t *s = skin->pix + k * skin->stride; for (int i = 0; i < w; i++) row[i] = pal[s[from_[i]]]; }
            uint16_t *d = on(x, y + j); int i = 0; if (!((uint32_t)d & 7)) for (; i + 4 <= w; i += 4) *(four_t *)(d + i) = *(four_t *)(row + i); for (; i < w; i++) d[i] = row[i];
        }
    }
    else part(x, y, w, h, 0, 0, 32, 32, false);
    frame(x, y, w, h, 32);
}
void ui_cursor(int x, int y, int w, int h, int phase) { int sx = phase / 10 & 1 ? 96 : 64; from = 8; if (h > 16) part(x + 8, y + 8, w - 16, h - 16, sx + 8, 8, 16, 16, true); frame(x, y, w, h, sx); }
void ui_arrow(int x, int y, int up) { part(x, y, 16, 8, 40, up ? 8 : 16, 16, 8, true); }
int ui_letter(int x, int y, int color, int c) {
    if (c >= 0xa0 && c <= 0xff) c += 127 - 0xa0; else if (c < 32 || c > 126) c = c == 0x92 || c == 0x91 ? '\'' : c == 0x93 || c == 0x94 ? '"' : c == 0x85 ? '.' : '?';
    const uint8_t *g = font + (c - 32) * 12; if (y < 0 || y + 13 > SH || x < 0 || x + 7 > SW) return 6;
    for (int j = 0; j < 12; j++) if (g[j]) { uint16_t *d = on(x + 1, y + 1 + j); const uint8_t *s = skin->pix + (32 + j) * skin->stride + 16; for (int i = 0; i < 6; i++) if (g[j] >> i & 1) d[i] = pal[s[i]]; }
    for (int j = 0; j < 12; j++) if (g[j]) { uint16_t *d = on(x, y + j); const uint8_t *s = skin->pix + (color / 10 * 16 + 52 + j) * skin->stride + color % 10 * 16 + 2; for (int i = 0; i < 6; i++) if (g[j] >> i & 1) d[i] = pal[s[i]]; }
    return 6;
}
/* `$` and a letter: one of the game's 52 icons, twelve wide. -1 if it is not one. */
int icon_of(int dollar, int c) { return dollar != '$' ? -1 : c >= 'A' && c <= 'Z' ? c - 'A' : c >= 'a' && c <= 'z' ? c - 'a' + 26 : -1; }
int ui_icon(int x, int y, int color, int k) {
    static const uint16_t *icons; int size; if (!icons) icons = load("icons.bin", 0, &size); if (!icons || y < 0 || y + 13 > SH || x < 0 || x + 13 > SW) return 12; const uint16_t *g = icons + 12 * k;
    for (int j = 0; j < 12; j++) { uint16_t *d = on(x + 1, y + 1 + j); const uint8_t *s = skin->pix + (32 + j) * skin->stride + 16; for (int i = 0; i < 12; i++) if (g[j] >> i & 1) d[i] = pal[s[i]]; }
    for (int j = 0; j < 12; j++) { uint16_t *d = on(x, y + j); const uint8_t *s = skin->pix + (color / 10 * 16 + 52 + j) * skin->stride + color % 10 * 16 + 2; for (int i = 0; i < 12; i++) if (g[j] >> i & 1) d[i] = pal[s[i]]; }
    return 12;
}
int ui_text(int x, int y, int color, const char *s);
void ui_text_into(uint16_t *to, int w, int h, int color, const char *s) { memset(to, 0, w * h * 2); other = to; other_w = w; char t[16]; snprintf(t, sizeof t, "%.*s", (w - 1) / 6, s); ui_text(0, 0, color, t); other = NULL; }
int ui_width(const char *s) { int w = 0; for (; *s; s++) if (icon_of(*s, s[1]) >= 0) { w += 12; s++; } else w += 6; return w; }
int ui_text(int x, int y, int color, const char *s) { int x0 = x, k; while (*s) if ((k = icon_of(*s, s[1])) >= 0) { x += ui_icon(x, y, color, k); s += 2; } else x += ui_letter(x, y, color, (uint8_t)*s++); return x - x0; }
void ui_right(int x, int y, int color, const char *s) { ui_text(x - ui_width(s), y, color, s); }
void ui_num(int x, int y, int color, int n) { char t[16]; snprintf(t, sizeof t, "%d", n); ui_right(x, y, color, t); }
/* A CharSet's character looking down, with step `pose`; grey if they are out of it. `k` says which of four places to keep it in. */
void ui_chara(int k, int n, int index, int pose, int x, int y, bool grey) {
    static image_t *f[4]; static int was[4] = {-1, -1, -1, -1}; int size; if (n < 0) return;
    n = 8 * n + (index & 7); if (was[k] != n) { free(f[k]); f[k] = load("char%04d.img", n, &size); was[k] = n; } const image_t *m = f[k]; if (!m || !m->w) return;
    ui_top = MIN(ui_top, y); ui_bottom = MAX(ui_bottom, y + 32);
    for (int j = 0; j < 32; j++) { const uint8_t *s = m->pix + (64 + j) * m->stride + pose * 24; uint16_t *d = on(x, y + j);
        for (int i = 0; i < 24; i++) if (s[i]) { const uint8_t *c = m->pal + 3 * s[i]; int r = c[0], g = c[1], b = c[2]; if (grey) r = g = b = (r * 299 + g * 587 + b * 114) / 1000; d[i] = (r >> 3) << 11 | (g >> 3) << 6 | (b >> 3) << 1 | 1; } }
}
void ui_charas_free(void) { for (int k = 0; k < 4; k++) ui_chara(k, 0x7fff, 0, 0, 0, 0, false); }
/* The System's marks beside who may wear a thing: 0 it is better, 1 the same, 2 worse, 3 it is on. */
void ui_mark(int row, int phase, int x, int y) { part(x, y, 8, 8, 128 + 8 * phase, 8 * row, 8, 8, true); }
void ui_face(int n, int index, int x, int y, bool turned) {
    static image_t *f; static int was = -1; int size; if (n < 0) return;
    if (n != was) { free(f); f = load("face%03d.img", n, &size); was = n; } if (!f) return;
    for (int j = 0; j < 48; j++) { const uint8_t *s = f->pix + (index / 4 * 48 + j) * f->stride + index % 4 * 48; uint16_t *d = on(x, y + j); for (int i = 0; i < 48; i++) if (s[i]) { const uint8_t *c = f->pal + 3 * s[i]; d[turned ? 47 - i : i] = (c[0] >> 3) << 11 | (c[1] >> 3) << 6 | (c[2] >> 3) << 1 | 1; } }
}
void ui_draw(void) {
    if (ui_bottom <= ui_top) return;
    rdpq_set_mode_copy(true); surface_t s = surface_make_linear(sheet[cur] + ui_top * SW, FMT_RGBA16, SW, ui_bottom - ui_top); rdpq_tex_blit(&s, 0, ui_top, NULL);
}
void arrow_draw(int x, int y) {
    static uint16_t *lut; static int was = -1; if (!lut) lut = malloc_uncached(512); if (was != now_skin) { was = now_skin; memcpy(lut, pal, 512); lut[0] = 0; }
    rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(lut, 0, 256); surface_t s = surface_make(skin->pix, FMT_CI8, skin->w, skin->h, skin->stride);
    rdpq_tex_upload_sub(TILE0, &s, NULL, 40, 16, 56, 24); rdpq_texture_rectangle(TILE0, x, y, x + 16, y + 8, 40, 16);
}
/* The time left, with the System's own digits. */
static void clock_draw(int left, int at, bool fight) {
    int all_ = left / 60, m = all_ / 60, d[5] = {m / 10 % 10, m % 10, 10, all_ % 60 / 10, all_ % 10}, y = fight ? 140 : talking && ui_top < 20 ? 220 : 4; d[4] = all_ % 60 % 10;
    static uint16_t *lut; if (!lut) lut = malloc_uncached(512); memcpy(lut, pal, 512); lut[0] = 0; rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(lut, 0, 256); surface_t s = surface_make(skin->pix, FMT_CI8, skin->w, skin->h, skin->stride);
    for (int i = 0; i < 5; i++) if (i != 2 || left % 60 >= 30) { int x = 32 + 8 * d[i]; rdpq_tex_upload_sub(TILE0, &s, NULL, x, 32, x + 8, 48); rdpq_texture_rectangle(TILE0, at + 8 * i, y, at + 8 + 8 * i, y + 16, x, 32); }
}
void timer_draw(bool fight) {
    extern bool timer_shown, timer_fights; if (timer_shown && (!fight || timer_fights)) clock_draw(timer_left, 4, fight);
    if (clock2.shown && (!fight || clock2.fights)) clock_draw(clock2.left, SW - 44, fight);
}
