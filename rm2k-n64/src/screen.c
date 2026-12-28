/* What is seen: everything drawn again every frame, back to front, as RM2k
 * does. The tint is worked out on the palettes, 256 colours an image, and
 * not on the pixels. */
#include "rm2k.h"
#include <malloc.h>
#include <math.h>
#define SHEETS 256
#define ROOM_LEFT (4 * SW * SH)                      /* four pictures of the whole screen */
typedef struct { image_t *img; const uint8_t *pal; surface_t surf; uint16_t *tlut[3]; int tinted, turn, used; } tex_t;
/* A CharSet comes by its eight characters, of which a map shows one or two: the
 * whole is 74 KB, and a map with thirty of them had no room on 4 MB. Their
 * palette is one, and so is its tint. */
static tex_t chip, pano, sheet[SHEETS]; static image_t *cut[8 * SHEETS]; const kind_t *kinds; int n_kinds; static int chip_n = -1, pano_n = -1, loads;
tone_t tone = {100, 100, 100, 100, 100, 100, 100, 100, 0}; double flash; int flash_rgb[3], flash_time;
int pan_x, pan_y, pan_to_x, pan_to_y, pan_speed; bool pan_locked, numbers; static int lock_x, lock_y; int fade, fade_to; int shake_power, shake_speed, shake_time, shake_x;
static struct { bool loop_x, loop_y, auto_x, auto_y; int sx, sy; } sky; static int pano_x, pano_y, drawn_tiles, drawn_charas;
extern bool tile_above(int kind);
/* What the drawing asks of each kind of tile, worked out when the map loads:
 * whether it goes above, whether it draws, and its four drawings. */
typedef struct { uint16_t draw[4]; uint8_t above, water, blank, pad; } look_t; static look_t looks[1024];

static int hard_light(int t, int c) { return t < 128 ? 2 * t * c / 255 : 255 - 2 * (255 - t) * (255 - c) / 255; }
static int tone_key(void) { return 1 << 30 | (int)(tone.r * 128 / 100) << 21 | (int)(tone.g * 128 / 100) << 14 << 0 | ((int)(tone.b * 128 / 100) & 127) << 7 | ((int)(tone.s * 128 / 100) >> 1); }
static void tint(tex_t *t, bool keyed) {
    int key = tone_key() ^ (int)(tone.b * 128 / 100) << 22; if (t->tinted == key) return;
    t->tinted = key; t->turn = (t->turn + 1) % 3; uint16_t *to = t->tlut[t->turn];
    int r = MIN(255, tone.r * 128 / 100), g = MIN(255, tone.g * 128 / 100), b = MIN(255, tone.b * 128 / 100), s = tone.s * 128 / 100;
    for (int i = 0; i < 256; i++) {
        const uint8_t *c = t->pal + 3 * i; int R = c[0], G = c[1], B = c[2];
        if (s != 128) { int l = (R * 299 + G * 587 + B * 114) / 1000; R = MAX(0, MIN(255, l + (R - l) * s / 128)); G = MAX(0, MIN(255, l + (G - l) * s / 128)); B = MAX(0, MIN(255, l + (B - l) * s / 128)); }
        to[i] = (hard_light(r, R) >> 3) << 11 | (hard_light(g, G) >> 3) << 6 | (hard_light(b, B) >> 3) << 1 | (i || !keyed);
    }
}
static bool open_tex(tex_t *t, const char *fmt, int n) {
    int size; t->img = load(fmt, n, &size); if (!t->img) return false;
    t->surf = surface_make(t->img->pix, FMT_CI8, t->img->w, t->img->h, t->img->stride); t->tinted = 0; t->pal = t->img->pal;
    for (int i = 0; i < 3; i++) if (!t->tlut[i]) t->tlut[i] = malloc_uncached(512);
    return true;
}
static void close_tex(tex_t *t) { free(t->img); t->img = NULL; for (int i = 0; i < 3; i++) { if (t->tlut[i]) free_uncached(t->tlut[i]); t->tlut[i] = NULL; } }
void screen_init(void) {}
/* The characters' sheets go while something else needs the room: each comes
 * back when it is drawn. */
static void close_sheet(int n) {
    tex_t *t = &sheet[n]; if (!t->pal) return;
    for (int i = 8 * n; i < 8 * n + 8; i++) { free(cut[i]); cut[i] = NULL; } free((void *)t->pal); t->pal = NULL; close_tex(t);
}
static image_t *open_cut(int n, int index) {
    int k = 8 * n + (index & 7), size; tex_t *t = &sheet[n]; if (cut[k]) return cut[k];
    image_t *m = load("char%04d.img", k, &size); if (!m) return NULL;      /* and this may have closed the others */
    if (!t->pal) { uint8_t *pal = malloc(768); if (!pal) { free(m); return NULL; } memcpy(pal, m->pal, 768); t->pal = pal; t->tinted = 0; for (int i = 0; i < 3; i++) if (!t->tlut[i]) t->tlut[i] = malloc_uncached(512); }
    return cut[k] = m;
}
/* Who a map shows is brought as it loads, in the black, and not as each comes
 * into view, which took a frame from whoever was walking. Not where that would
 * leave no room for its pictures: there they still come one by one. */
void screen_ready(void) {
    heap_stats_t h; int n = 0; sys_get_heap_stats(&h);
    for (int i = -1; i < n_events && h.total - h.used > ROOM_LEFT; i++) {
        const chara_t *c = i < 0 ? &hero : &events[i]; if (c->sheet < 0 || c->sheet >= SHEETS || (i >= 0 && !c->page) || cut[8 * c->sheet + (c->index & 7)]) continue;
        if (open_cut(c->sheet, c->index)) sheet[c->sheet].used = loads; if (++n % 8 == 0) sys_get_heap_stats(&h);
    }
}
void screen_rest(void) { rspq_wait(); for (int i = 0; i < SHEETS; i++) close_sheet(i); }
static void chips_open(void) {
    int size;
    if (chipset->sheet != chip_n) {
        if (chip.img) close_tex(&chip); 
        free((void *)kinds); kinds = NULL; n_kinds = 0; chip_n = chipset->sheet; if (chip_n < 0) return;   /* a ChipSet with no image: a map in black */
        uint32_t *t = load("chip%03d.tab", chip_n, &size); if (!t || !open_tex(&chip, "chip%03d.img", chip_n)) { missing("ChipSet", chip_n); free(t); chip_n = -1; return; }
        n_kinds = t[0]; kinds = (const kind_t *)(t + 1); memmove(t, t + 1, size - 4); kinds = (const kind_t *)t;
    }
    for (int k = 0; k < n_kinds && k < 1024; k++) { look_t *l = &looks[k]; int id = kinds[k].id; for (int i = 0; i < 4; i++) l->draw[i] = kinds[k].draw[i]; l->above = tile_above(k); l->water = id < 3000; l->blank = id == 10000; }
}
/* The map with another ChipSet, until one leaves it: the same tiles by their
 * numbers, which may be elsewhere in the new one's drawing. */
static int kind_of(int id) { for (int k = 0; k < n_kinds; k++) if (kinds[k].id == id) return k; return 0; }
void chipset_change(int id) {
    static uint16_t was[1024], to[1024]; int n = MIN(n_kinds, 1024), old = chip_n; for (int k = 0; k < n; k++) was[k] = kinds[k].id;
    rspq_wait(); chipset = chipset_row(id); chips_open(); if (chip_n == old || chip_n < 0) return;
    for (int k = 0; k < n; k++) to[k] = kind_of(was[k]);
    uint16_t *c = (uint16_t *)AT(map, map->cells); for (int i = 0; i < 2 * map->w * map->h; i++) c[i] = to[c[i]];
    for (int i = 0; i < n_events; i++) if (events[i].page && events[i].tile >= 0) events[i].tile = to[events[i].tile];
}
int event_tile(const page_t *p) { return chipset == chipset_row(map->chipset) ? p->index : kind_of(10000 + p->tile); }
void screen_map(void) {
    int size; loads++;
    for (int i = 0; i < SHEETS; i++) if (sheet[i].used < loads - 2) close_sheet(i);
    if (map->pano != pano_n && pano.img) { close_tex(&pano); pano_n = -1; }   /* first, so that both are never there at once */
    chips_open();
    sky.loop_x = map->loop_x; sky.loop_y = map->loop_y; sky.auto_x = map->auto_x; sky.auto_y = map->auto_y; sky.sx = map->sx; sky.sy = map->sy;
    if (map->pano != pano_n) { if (pano.img) close_tex(&pano); pano_n = map->pano; if (pano_n >= 0) open_tex(&pano, "pano%03d.img", pano_n); }
    pano_x = pano_y = 0;
}
void screen_io(void) {
    int n = pano_n; IO(n); if (!io_writing && n != pano_n) { rspq_wait(); if (pano.img) close_tex(&pano); pano_n = n; if (n >= 0) open_tex(&pano, "pano%03d.img", n); }
    IO(sky); IO(pano_x); IO(pano_y); IO(lock_x); IO(lock_y); IO(pan_x); IO(pan_y); IO(pan_to_x); IO(pan_to_y); IO(pan_speed); IO(pan_locked);
}
void screen_pano(int n, const int32_t *p) { if (n < 0) { rspq_wait(); if (pano.img) close_tex(&pano); pano_n = -1; return; }   /* one with no name is none */
    if (n != pano_n) { rspq_wait(); if (pano.img) close_tex(&pano); pano_n = n; open_tex(&pano, "pano%03d.img", n); } sky.loop_x = p[0]; sky.loop_y = p[1]; sky.auto_x = p[2]; sky.sx = p[3]; sky.auto_y = p[4]; sky.sy = p[5]; pano_x = pano_y = 0; }
static double towards(double a, double b, int left) { return left > 0 ? a + (b - a) / left : b; }
int flashes;                                         /* for how long somebody's flash goes on */
void screen_update(void) {
    if (tone.time > 0) { tone.r = towards(tone.r, tone.to_r, tone.time); tone.g = towards(tone.g, tone.to_g, tone.time); tone.b = towards(tone.b, tone.to_b, tone.time); tone.s = towards(tone.s, tone.to_s, tone.time); tone.time--; }
    else { tone.r = tone.to_r; tone.g = tone.to_g; tone.b = tone.to_b; tone.s = tone.to_s; }
    show_update(); if (flashes > 0 && flashes--) for (int i = -1; i < n_events; i++) { chara_t *c = i < 0 ? &hero : &events[i]; if (c->flash_time > 0) { c->flash -= c->flash / c->flash_time; if (!--c->flash_time) c->flash = 0; } }
    if (flash_time > 0) { flash -= flash / flash_time; if (!--flash_time) flash = 0; }
    if (shake_time > 0) { shake_time--; int wide = 1 + 2 * shake_power, to = -(int)(wide * sinf((shake_time * 4 * (shake_speed + 2)) % 256 * (float)M_PI / 128)), most = shake_speed * wide / 8 + 1; shake_x = shake_time ? MAX(shake_x - most, MIN(shake_x + most, to)) : 0; }
    if (fade < fade_to) fade = MIN(fade + 8, fade_to); else if (fade > fade_to) fade = MAX(fade - 8, fade_to);
#define GO(a, b) { int d = b - a; a += d > pan_speed ? pan_speed : d < -pan_speed ? -pan_speed : d; }
    GO(pan_x, pan_to_x); GO(pan_y, pan_to_y);
    if (sky.auto_x && sky.sx) pano_x += sky.sx < 0 ? 1 << -sky.sx : -(1 << sky.sx);   /* RM2k's: a speed over 0 takes the picture right, or down */
    if (sky.auto_y && sky.sy) pano_y += sky.sy < 0 ? 1 << -sky.sy : -(1 << sky.sy);
}
int cam_x, cam_y, far_x, far_y; static int laps_x, laps_y; static bool cam_new;
static int at_x(const chara_t *c) { return c->x * 16 - (c->x - c->from_x) * c->left / 16; }
static int at_y(const chara_t *c) { return c->y * 16 - (c->y - c->from_y) * c->left / 16; }

static int seen_at(int v, int size, bool loops) { return loops ? round_to(v + 24, size * 16) - 24 : v; }   /* a character half out of one side is not drawn at the other: no map that goes round is as narrow as the screen */
int on_x(const chara_t *c) { return seen_at(at_x(c) - cam_x, map->w, LOOP_X); }
int on_y(const chara_t *c) { return seen_at(at_y(c) - cam_y, map->h, LOOP_Y); }

static void draw_pano(int cx, int cy) {
    if (pano_n < 0 || !pano.img) return;
    int quake = cx - cam_x; cx = cam_x;               /* an earthquake takes it as it takes the tiles, one that stays still too */
    cx += far_x - cam_x; cy += far_y - cam_y;
    int w = pano.img->w, h = pano.img->h, x, y;
    if (sky.loop_x) x = -((cx / 2 + pano_x / 32) % w + w) % w; else x = !LOOP_X && w > SW && map->w * 16 > SW ? -MIN(cx * (w - SW) / (map->w * 16 - SW), cx) : 0;
    if (sky.loop_y) y = -((cy / 2 + pano_y / 32) % h + h) % h; else y = !LOOP_Y && h > SH && map->h * 16 > SH ? -MIN(cy * (h - SH) / (map->h * 16 - SH), cy) : 0;
    x -= quake; if (x > 0) x -= w;
    tint(&pano, false); rdpq_tex_upload_tlut(pano.tlut[pano.turn], 0, 256);
    for (int b = y; b < SH; b += h) for (int a = x; a < SW; a += w) {
        int s = MAX(0, -a) & ~7, t = MAX(0, -b), W = MIN(w - s, SW - a - s), H = MIN(h - t, SH - b - t); if (W <= 0 || H <= 0) continue;
        /* As many rows to a load as go in half the chip's memory, and never
         * one alone: copied, it reads the row before too. */
        int rows = 2048 / ((W + 7) & ~7);
        for (int r = 0; r < H; r += rows) {
            int e = MIN(r + rows, H), from = e - r == 1 && t + r > 0 ? r - 1 : r;
            rdpq_tex_upload_sub(TILE0, &pano.surf, NULL, s, t + from, s + W, t + e); rdpq_texture_rectangle(TILE0, a + s, b + t + r, a + s + W, b + t + e, s, t + r);
        }
    }
}
/* A tile is 256 bytes in a row in memory: the chip is told where, and to
 * bring them. The library's own way asks more questions than that takes. */
static void tiles_on(void) { rdpq_set_tile(TILE0, FMT_CI8, 0, 16, NULL); rdpq_set_tile_size(TILE0, 0, 0, 16, 16); rdpq_tex_upload_tlut(chip.tlut[chip.turn], 0, 256); }
static void load_tile(int k) { rdpq_set_texture_image_raw(0, PhysicalAddr(chip.img->pix + 256 * k), FMT_CI8, 16, 16); rdpq_load_tile(TILE0, 0, 0, 16, 16); }
static void draw_cells(bool above, int cx, int cy) { /* both layers: what is under goes first */
    if (!chip.img) return;
    static int16_t head[2][1024], next[2][21 * 16]; static int8_t col[2][21 * 16], row[2][21 * 16]; static const uint8_t back[4] = {0, 1, 2, 1}; int n[2] = {0, 0}, last[2] = {0, 0};
    memset(head, -1, sizeof head); int w = frames / (chipset->fast ? 12 : 24), water = chipset->cyclic ? w % 3 : back[w % 4], step = frames / 6 % 4, left = cx >> 4, up = cy >> 4;
    int cols[21]; for (int x = 0; x < 21; x++) { int v = round_x(left + x); cols[x] = v < 0 || v >= map->w ? -1 : v; }   /* past the map's edge, as a shake goes, there is nothing */
    for (int l = 0; l < 2; l++) {
        int m = 0, top = 0;
        for (int y = 0; y < 16; y++) { int r = round_y(up + y); if (r < 0 || r >= map->h) continue; const uint16_t *cells = (const uint16_t *)AT(map, map->cells) + (l * map->h + r) * map->w; for (int x = 0; x < 21; x++) {
            if (cols[x] < 0) continue; const look_t *q = &looks[cells[cols[x]]]; if (q->blank || q->above != above) continue;
            int d = q->draw[q->water ? water : step]; col[l][m] = x; row[l][m] = y; next[l][m] = head[l][d]; head[l][d] = m++; if (d >= top) top = d + 1;
        } }
        n[l] = m; last[l] = top;
    }
    if (!n[0] && !n[1]) return;
    drawn_tiles += n[0] + n[1]; tiles_on(); int ox = cx & 15, oy = cy & 15;
    for (int l = 0; l < 2; l++) for (int k = 0; k < last[l]; k++) if (head[l][k] >= 0) { load_tile(k); for (int i = head[l][k]; i >= 0; i = next[l][i]) { int x = col[l][i] * 16 - ox, y = row[l][i] * 16 - oy; rdpq_texture_rectangle(TILE0, x, y, x + 16, y + 16, 0, 0); } }
}
static int by_place(const void *a, const void *b) {
    const chara_t *p = *(chara_t *const *)a, *q = *(chara_t *const *)b; int d = on_y(p) - on_y(q); if (d) return d; if (p == &hero || q == &hero) return p == &hero ? 1 : -1;   /* beside anybody the hero is in front: RM2k's */
    d = on_x(p) - on_x(q); return d ? d : p->id - q->id;
}
extern int bush_at(int x, int y);
static chara_t *near_[1024]; static int n_near;       /* who is about on the screen: looked for once, and not for each layer */
static void look_near(int cx, int cy) {
    n_near = 0;
    for (int i = -1; i < n_events && n_near < 1023; i++) {
        chara_t *c = i < 0 ? &hero : &events[i];
        if (!LOOP_X && !LOOP_Y && !c->left) { int x = c->x * 16 - cx, y = c->y * 16 - cy; if (x < -48 || x > SW + 48 || y < -48 || y > SH + 48) continue; }
        if (c->hidden || (c->sheet < 0 && c->tile < 0) || (i >= 0 && !c->page)) continue;
        near_[n_near++] = c;
    }
    for (int k = 0; k < 2; k++) if (k != aboard && boat_map[k] == map->id && boat[k].sheet >= 0 && n_near < 1023) near_[n_near++] = &boat[k];
}
static void draw_charas(int layer, int cx, int cy) {
    static chara_t *list[1024]; int n = 0; const void *held_lut = NULL;
    for (int i = 0; i < n_near; i++) {
        chara_t *c = near_[i]; if (c->layer != layer) continue;
        int x = on_x(c) + cam_x - cx, y = on_y(c) + cam_y - cy; if (x > -24 && x < SW + 8 && y > -16 && y < SH + 16) list[n++] = c;
    }
    qsort(list, n, sizeof *list, by_place);
    for (int i = 0; i < n; i++) {
        chara_t *c = list[i]; int x = on_x(c) + cam_x - cx, y = on_y(c) + cam_y - cy; tex_t *t = &chip;
        /* The hero who walks through walls is half seen and beats with a light
         * blue: a game may do the one or a flash, but not one that goes on. */
        extern bool ghosting; bool ghost = c == &hero && ghosting; int seen = 255 - 32 * c->transparency, light = MIN(31, (int)c->flash), beat = frames % 60; const int *rgb = c->flash_rgb; static const int blue[3] = {8, 26, 31};
        if (ghost) { seen = MIN(seen, 128); if (light <= 0) { light = 4 + (beat < 30 ? beat : 60 - beat) * 18 / 30; rgb = blue; } }
        if (c->jumping) y -= 16 * (c->left > 128 ? STEP - c->left : c->left) / 128;
        image_t *m = chip.img; if (c->tile < 0) { if (c->sheet >= SHEETS || !(m = open_cut(c->sheet, c->index)) || !m->w) continue; t = &sheet[c->sheet]; t->used = loads; }   /* one with nothing drawn has no size */
        tint(t, true); if (t->tlut[t->turn] != held_lut) { held_lut = t->tlut[t->turn]; rdpq_tex_upload_tlut(t->tlut[t->turn], 0, 256); }
        if (light > 0 && m) { uint16_t *f = tint_pal(m, 100, 100, 100, 100, true); int w = light; for (int k = 1; k < 256; k++) { int v = f[k], R = v >> 11, G = v >> 6 & 31, B = v >> 1 & 31; f[k] = (R + (rgb[0] - R) * w / 31) << 11 | (G + (rgb[1] - G) * w / 31) << 6 | (B + (rgb[2] - B) * w / 31) << 1 | 1; } rdpq_tex_upload_tlut(f, 0, 256); held_lut = NULL; }
        if (seen < 255) { rdpq_set_mode_standard(); rdpq_mode_tlut(TLUT_RGBA16); rdpq_mode_alphacompare(1); rdpq_set_fog_color(RGBA32(0, 0, 0, seen)); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY_CONST); }
        if (c->tile >= 0 && !chip.img) continue; if (c->tile >= 0) { rdpq_set_tile(TILE0, FMT_CI8, 0, 16, NULL); rdpq_set_tile_size(TILE0, 0, 0, 16, 16); load_tile(looks[c->tile].draw[0]); rdpq_texture_rectangle(TILE0, x, y, x + 16, y + 16, 0, 0); }
        else {
            int pat = c->pattern == 3 ? 1 : c->pattern, sx = pat * 24, sy = c->face * 32; surface_t in = surface_make(m->pix, FMT_CI8, m->w, m->h, m->stride);
            /* Who stands in tall grass is seen through it from there down. */
            int hid = c->layer == SAME && !c->jumping && seen == 255 ? bush_at(c->x, c->y) : 0;
            rdpq_tex_upload_sub(TILE0, &in, NULL, sx, sy, sx + 24, sy + 32); rdpq_texture_rectangle(TILE0, x - 4, y - 16, x + 20, y + 16 - hid, sx, sy);
            if (hid) { rdpq_set_mode_standard(); rdpq_mode_tlut(TLUT_RGBA16); rdpq_mode_alphacompare(1); rdpq_set_fog_color(RGBA32(0, 0, 0, 128)); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY_CONST); rdpq_texture_rectangle(TILE0, x - 4, y + 16 - hid, x + 20, y + 16, sx, sy + 32 - hid); rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16); }
        }
        if (seen < 255) { rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16); }
        drawn_charas++;
    }
}
static void veil(int r, int g, int b, int a) {
    if (a <= 0) return;
    rdpq_set_mode_standard(); rdpq_mode_combiner(RDPQ_COMBINER_FLAT); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY); rdpq_set_prim_color(RGBA32(r, g, b, MIN(a, 255))); rdpq_fill_rectangle(0, 0, SW, SH);
}
int hero_sx, hero_sy;                                 /* the hero's middle on the screen: a zoom goes to it */
void camera_here(void) { lock_x = at_x(&hero); lock_y = at_y(&hero); }
void camera_new(void) { laps_x = laps_y = 0; cam_new = true; }   /* a teleport is not walking there */
/* Where the screen is, now: a message or a picture may ask before a map is first drawn. */
void camera(void) {
    int hx = at_x(&hero), hy = at_y(&hero); if (!pan_locked) { lock_x = hx; lock_y = hy; }
    int W = map->w * 16, H = map->h * 16, was_x = cam_x, was_y = cam_y;
    if (LOOP_X) cam_x = round_to(lock_x - 144 + pan_x / 16, W); else cam_x = MAX(0, MIN(W - SW, MAX(0, MIN(W - SW, lock_x - 144)) + pan_x / 16));
    if (LOOP_Y) cam_y = round_to(lock_y - 112 + pan_y / 16, H); else cam_y = MAX(0, MIN(H - SH, MAX(0, MIN(H - SH, lock_y - 112)) + pan_y / 16));
    /* What goes with the map —a picture, the panorama— does not jump when it goes round. */
    if (!cam_new) { int dx = cam_x - was_x, dy = cam_y - was_y; if (LOOP_X) laps_x += dx > W / 2 ? -1 : dx < -W / 2; if (LOOP_Y) laps_y += dy > H / 2 ? -1 : dy < -H / 2; }
    cam_new = false; far_x = cam_x + laps_x * W; far_y = cam_y + laps_y * H; hero_sx = MAX(0, MIN(SW, on_x(&hero) + 8)); hero_sy = MAX(0, MIN(SH, on_y(&hero) + 8));
}
/* What the memory is taken by, more or less, for Z: a look at it a second. What
 * nobody here says is theirs is "other". `ram_base` is what there is from the
 * start: the game's data, the letters and the like. */
static int sized(const void *p) { return p ? malloc_usable_size((void *)p) : 0; }
static int ram[9]; int ram_base; enum { R_ALL, R_CODE, R_SCREENS, R_DATA, R_TILES, R_PEOPLE, R_PICTURES, R_SOUND, R_FREE };
#define SCREENS (3 * SW * SH * 2 + 2 * SW * SH * 2 + 512 * 192)   /* the television's three, ui.c's two, and show.c's palettes */
int ram_used(void) { heap_stats_t h; sys_get_heap_stats(&h); return h.used; }
static void ram_look(void) {
    extern int pics_bytes(void), keep_bytes, keep_bank_bytes; heap_stats_t h; sys_get_heap_stats(&h);
    ram[R_ALL] = get_memory_size(); ram[R_CODE] = ram[R_ALL] - h.total; ram[R_SCREENS] = SCREENS; ram[R_SOUND] = keep_bytes + keep_bank_bytes; ram[R_DATA] = ram_base; ram[R_FREE] = h.total - h.used;
    ram[R_TILES] = sized(chip.img) + sized(kinds) + sized(pano.img) + sized(map) + sized(events); ram[R_PICTURES] = pics_bytes();
    ram[R_PEOPLE] = 0; for (int i = 0; i < 8 * SHEETS; i++) ram[R_PEOPLE] += sized(cut[i]);
}
static void ram_show(int y) {
    static int since = -1000; if (frames - since >= 60 || frames < since) { since = frames; ram_look(); }
    int other = ram[R_ALL]; for (int i = R_CODE; i <= R_FREE; i++) other -= ram[i];
#define KB(i) (ram[i] + 512) >> 10
    rdpq_text_printf(NULL, 1, 24, y, "RAM %d KB, free %d, other %d", KB(R_ALL), KB(R_FREE), (other + 512) >> 10);
    rdpq_text_printf(NULL, 1, 24, y + 12, " program %d screens %d data %d", KB(R_CODE), KB(R_SCREENS), KB(R_DATA));
    rdpq_text_printf(NULL, 1, 24, y + 24, " map %d people %d pics %d sound %d", KB(R_TILES), KB(R_PEOPLE), KB(R_PICTURES), KB(R_SOUND));
}
void screen_draw(void) {
    camera(); int cx = cam_x, cy = cam_y; cx += shake_time ? shake_x : 0; drawn_tiles = drawn_charas = 0;
    if (pano_n < 0 || cx != cam_x) rdpq_clear(RGBA32(0, 0, 0, 255));
    rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16);
    draw_pano(cx, cy); if (chip.img) tint(&chip, true);
    look_near(cx, cy); draw_cells(false, cx, cy); draw_charas(BELOW, cx, cy); draw_charas(SAME, cx, cy);
    draw_cells(true, cx, cy); draw_charas(ABOVE, cx, cy);
    show_weather(); if (flash > 0) veil(flash_rgb[0] * 8, flash_rgb[1] * 8, flash_rgb[2] * 8, flash * 8);
    if (!game->newer) anim_draw(cx, cy); show_pics(cx, cy); if (game->newer) anim_draw(cx, cy); talk_draw(); extern void timer_draw(bool fight); timer_draw(false); veil(0, 0, 0, fade);
    if (numbers) { ram_show(148); extern float cpu, all; extern const char *stamp; rdpq_text_print(NULL, 1, 24, 64, stamp); rdpq_text_printf(NULL, 1, 24, 28, "%2.0f fps  CPU %4.1f ms  frame %4.1f ms", display_get_fps(), cpu, all); extern int sound_dry, sound_dry_map, sound_wait, sound_wait_map, sound_low; rdpq_text_printf(NULL, 1, 24, 88, "SOUND dry %d (map %d)  low %d", sound_dry, sound_dry_map, sound_low); rdpq_text_printf(NULL, 1, 24, 100, "      wait %d ms (map %d)", sound_wait, sound_wait_map);
#ifdef SOUND_RAM
        extern int keep_wanted, keep_there, keep_bytes, keep_missed; extern bool keep_bank; rdpq_text_printf(NULL, 1, 24, 112, "IN RAM instruments %s, noises %d/%d", keep_bank ? "yes" : "NO", keep_there, keep_wanted); rdpq_text_printf(NULL, 1, 24, 124, "      %d noises played off the ROM", keep_missed);
#endif
        rdpq_text_printf(NULL, 1, 24, 40, "map %d  %d,%d  %d tiles  %d characters", map->id, hero.x, hero.y, drawn_tiles, drawn_charas); extern uint32_t rspq_missed_wakes; if (rspq_missed_wakes) rdpq_text_printf(NULL, 1, 24, 76, "RSP woken again %d", (int)rspq_missed_wakes); }   /* tools/libdragon.patch: a hang that was not */
}
