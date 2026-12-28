/* Pictures, the weather, and battle animations: RM2k's rules as EasyRPG has them. */
#include "rm2k.h"
#include <math.h>
#include <malloc.h>
/* `sx`, `sy`: where its ShowPicture said, if it is `placed`: they are where a
 * saved game had nothing, and one from before them does not say so. */
typedef struct { int n; image_t *img; bool on, fixed, keyed, placed; int16_t sx, sy; double x, y, zoom, tr, r, g, b, s, power, fx, fy, fzoom, ftr, fr, fg, fb, fs, fpower, turn; int time, effect, wave; } pic_t;
static pic_t pics[51]; int weather, weather_power; static float wave_of[256];
/* Palettes for the pictures of a frame: three frames' worth, since the chip
 * is behind by up to two. */
static uint16_t *pals; static int pal_at;
void show_init(void) { if (!pals) pals = malloc_uncached(512 * 192); }   /* at the start: later there may be no room */
#define HL(t, c) ((t) < 128 ? 2 * (t) * (c) / 255 : 255 - 2 * (255 - (t)) * (255 - (c)) / 255)
static void toned(int *R, int *G, int *B, int r, int g, int b, int s) { if (s != 128) { int l = (*R * 299 + *G * 587 + *B * 114) / 1000; *R = MAX(0, MIN(255, l + (*R - l) * s / 128)); *G = MAX(0, MIN(255, l + (*G - l) * s / 128)); *B = MAX(0, MIN(255, l + (*B - l) * s / 128)); } *R = HL(r, *R); *G = HL(g, *G); *B = HL(b, *B); }
/* What is drawn with no picture —the weather— has the screen's tone too. */
static color_t in_tone(int R, int G, int B, int a) { int r = tone.r * 1.28, g = tone.g * 1.28, b = tone.b * 1.28, s = tone.s * 1.28; if (r != 128 || g != 128 || b != 128 || s != 128) toned(&R, &G, &B, r, g, b, s); return RGBA32(R, G, B, a); }
uint16_t *tint_pal(const image_t *img, int r, int g, int b, int s, bool keyed) {
    show_init();
    uint16_t *to = pals + 256 * (pal_at++ % 192); r = r * 128 / 100; g = g * 128 / 100; b = b * 128 / 100; s = s * 128 / 100;
    bool plain = r == 128 && g == 128 && b == 128 && s == 128;
    for (int i = 0; i < 256; i++) {
        int R = img->pal[3 * i], G = img->pal[3 * i + 1], B = img->pal[3 * i + 2];
        if (!plain) toned(&R, &G, &B, r, g, b, s);
        to[i] = (R >> 3) << 11 | (G >> 3) << 6 | (B >> 3) << 1 | (i || !keyed);
    }
    return to;
}
/* Two pictures of one image, as a landscape that goes round is made of, are one in memory. */
static bool shared(const pic_t *p) { for (int i = 1; i <= 50; i++) if (&pics[i] != p && pics[i].img == p->img) return true; return false; }
static image_t *image_of(int n) { int size; for (int i = 1; i <= 50; i++) if (pics[i].on && pics[i].img && pics[i].n == n) return pics[i].img; return load("pic%03d.img", n, &size); }
void pic_erase(int id) { if (id < 1 || id > 50) return; pic_t *p = &pics[id]; if (p->img && !shared(p)) { rspq_wait(); free(p->img); } memset(p, 0, sizeof *p); }
void pics_io(void) {
    int n = 0; if (io_writing) for (int i = 1; i <= 50; i++) n += pics[i].on; IO(n); int i = 0;
    for (; n > 0; n--) { if (io_writing) do i++; while (!pics[i].on); IO(i); if (i < 1 || i > 50) return; pic_t q = pics[i]; q.img = NULL; IO(q); if (!io_writing) { pic_erase(i); q.img = image_of(q.n); if (q.img) pics[i] = q; } }
}
int pics_on(void) { int n = 0; for (int i = 1; i <= 50; i++) n += pics[i].on; return n; }
void pics_erase(void) { for (int i = 1; i <= 50; i++) if (pics[i].on) pic_erase(i); }
#define PV(i) (p[1] ? vars[in_(p[i], 5001)] : p[i])
void pic_show(const int32_t *p, int n) {
    int id = p[0]; if (id < 1 || id > 50) return; pic_t *q = &pics[id]; int img = p[n - 1];
    if (!(q->on && q->n == img)) { pic_erase(id); if (img < 0) return; q->img = image_of(img); if (!q->img) return; }
    q->n = img; q->on = true; q->x = q->fx = q->sx = PV(2); q->y = q->fy = q->sy = PV(3); q->placed = true; q->fixed = p[4]; q->zoom = q->fzoom = p[5]; q->tr = q->ftr = p[6]; q->keyed = p[7];
    extern void camera(void); if (q->fixed) { camera(); q->x = q->fx += far_x; q->y = q->fy += far_y; }
    q->r = q->fr = p[8]; q->g = q->fg = p[9]; q->b = q->fb = p[10]; q->s = q->fs = p[11]; q->effect = p[12]; q->power = q->fpower = p[13]; q->turn = 0; q->wave = 0; q->time = 0;
}
void pic_move(const int32_t *p, int n) {
    int id = p[0]; if (id < 1 || id > 50 || !pics[id].on) return; pic_t *q = &pics[id];
    /* One that goes with the map: the first runtimes add to where it was going
     * its place less its ShowPicture's, each time; the later ones take it to
     * that place of the screen as it is now. Asked of the games' own RPG_RT:
     * EasyRPG leaves it still. */
    if (!q->fixed) { q->fx = PV(2); q->fy = PV(3); }
    else if (game->newer) { extern void camera(void); camera(); q->fx = PV(2) + far_x; q->fy = PV(3) + far_y; }
    else if (q->placed) { q->fx += PV(2) - q->sx; q->fy += PV(3) - q->sy; }
    q->fzoom = p[5]; q->ftr = p[6]; q->fr = p[8]; q->fg = p[9]; q->fb = p[10]; q->fs = p[11]; q->time = p[14] * 6;
    if (!q->effect && !q->fpower) return;
    if (q->effect == p[12]) q->fpower = p[13]; else if (!p[12]) { if (q->effect == 1) q->effect = 0; else q->fpower = 0; } else { q->effect = p[12]; q->power = q->fpower = p[13]; }
}
typedef struct { int t, x, y; } drop_t; static drop_t drops[100];
static struct { int id, frame; chara_t *on; bool everywhere; } an; static const uint8_t *anims; static image_t *an_img; static int an_n = -1;
const anim_t *anim_get(int id) { int size; if (!anims) anims = load("animations.bin", 0, &size); const uint32_t *h = (const uint32_t *)anims; return id < 1 || id >= (int)h[1] ? NULL : (const anim_t *)AT(anims, h[0]) + id; }
const void *anims_base(void) { return anims; }
int pics_bytes(void) {                               /* an image two pictures share, once */
    int n = an_img ? malloc_usable_size(an_img) : 0;
    for (int i = 1; i <= 50; i++) { int j = 1; while (j < i && !(pics[j].on && pics[j].img == pics[i].img)) j++; if (pics[i].on && pics[i].img && j == i) n += malloc_usable_size(pics[i].img); }
    return n;
}
const image_t *anim_sheet(int n) { int size; if (n != an_n) { rspq_wait(); free(an_img); an_img = n < 0 ? NULL : load("anim%03d.img", n, &size); an_n = n; } return an_img; }
int anim_start(int id, chara_t *on, bool everywhere) { const anim_t *a = anim_get(id); if (!a) return 0; an.id = id; an.frame = 0; an.on = on; an.everywhere = everywhere; return a->n_frames * 2; }
void anim_stop(void) { an.id = 0; an.on = NULL; }
bool anim_running(void) { return an.id != 0; }
bool anim_only_heard; extern bool fighting; void fight_struck(int r, int g, int b, int power);   /* on the party an animation is only heard */
void anim_timing(int id, int frame) {
    const anim_t *a = anim_get(id); const timing_t *t = AT(anims, a->timings);
    for (int i = 0; i < a->n_timings; i++) if (t[i].frame == frame + 1) { noise_play(t[i].sound); if (t[i].scope && anim_only_heard) continue; if (t[i].scope == 1 && fighting) fight_struck(t[i].r, t[i].g, t[i].b, t[i].power); if (t[i].scope == 2) { flash_rgb[0] = t[i].r; flash_rgb[1] = t[i].g; flash_rgb[2] = t[i].b; flash = t[i].power; flash_time = 12; } if (t[i].scope == 1 && an.on && !fighting) { an.on->flash = t[i].power; an.on->flash_time = 12; flashes = MAX(flashes, 12); an.on->flash_rgb[0] = t[i].r; an.on->flash_rgb[1] = t[i].g; an.on->flash_rgb[2] = t[i].b; } }
}
/* What a skill sounds like out of a fight: the first sound of its animation. */
void anim_sound(int id) { const anim_t *a = anim_get(id); if (!a) return; const timing_t *t = AT(anims, a->timings); for (int i = 0; i < a->n_timings; i++) if (t[i].sound >= 0) { noise_play(t[i].sound); return; } }
void show_update(void) {
    for (int i = 1; i <= 50; i++) {
        pic_t *p = &pics[i]; if (!p->on) continue; if (p->time > 0) p->time--; double d = p->time + 1;
#define TO(a, b) p->a = p->time > 0 ? p->a + (p->b - p->a) / d : p->b
        TO(x, fx); TO(y, fy); TO(zoom, fzoom); TO(tr, ftr); TO(r, fr); TO(g, fg); TO(b, fb); TO(s, fs); if (p->effect) TO(power, fpower);
        if (p->effect == 1) p->turn += p->power; if (p->effect == 2) p->wave += 8;
    }
    if (weather) for (int i = 0; i < 100; i++) {
        drop_t *q = &drops[i];
        if (weather == 1) { if (q->t > 0) { q->t--; q->y += 4; q->x--; } else if (rand() % 10 == 0) *q = (drop_t){12, rand() % SW, rand() % SH}; }
        else if (weather == 2) { if (q->t > 0) { q->t--; q->x -= rand() % 2; q->y += rand() % 3; } else if (rand() % 10 == 0) *q = (drop_t){30, rand() % SW, rand() % SH}; }
    }
    if (an.id) { if (!(an.frame & 1)) anim_timing(an.id, an.frame / 2); if (++an.frame >= anim_get(an.id)->n_frames * 2) an.id = 0; }
}
static void blend(int alpha) { rdpq_set_mode_standard(); rdpq_mode_tlut(TLUT_RGBA16); rdpq_mode_alphacompare(1); if (alpha < 255) { rdpq_set_fog_color(RGBA32(0, 0, 0, alpha)); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY_CONST); } }
/* Some lines of an image, and of them only what is on the screen: many are twice as wide. */
static void seen_blit(const surface_t *s, int x, int y, int line, int n) {
    int from = MAX(0, -x) & ~7, w = MIN(s->width - from, SW - x - from); if (w > 0 && n > 0) rdpq_tex_blit(s, x + from, y, &(rdpq_blitparms_t){.s0 = from, .t0 = line, .width = w, .height = n});
}
void show_pics(int cx, int cy) {
    for (int i = 1; i <= 50; i++) {
        pic_t *p = &pics[i]; if (!p->on || !p->img || p->zoom <= 0) continue; int alpha = 255 * (100 - (int)p->tr) / 100; if (alpha <= 0) continue;
        image_t *m = p->img; surface_t s = surface_make(m->pix, FMT_CI8, m->w, m->h, m->stride); double x = p->x - (cx - cam_x) - (p->fixed ? far_x : 0), y = p->y - (cy - cam_y) - (p->fixed ? far_y : 0);   /* an earthquake takes them all */
        blend(alpha); uint16_t *lut = tint_pal(m, p->r, p->g, p->b, p->s, p->keyed);
        /* And so does a flash of the screen, before how much of them is seen through. */
        if (flash >= 1) { int w = MIN(31, (int)flash); for (int k = 0; k < 256; k++) { int v = lut[k], R = v >> 11, G = v >> 6 & 31, B = v >> 1 & 31; lut[k] = (R + (flash_rgb[0] - R) * w / 31) << 11 | (G + (flash_rgb[1] - G) * w / 31) << 6 | (B + (flash_rgb[2] - B) * w / 31) << 1 | (v & 1); } }
        rdpq_tex_upload_tlut(lut, 0, 256);
        if (p->effect == 2 && p->power > 0) {
            if (!wave_of[64]) for (int k = 0; k < 256; k++) wave_of[k] = 4 * sinf(k * (float)M_PI / 128);
            float z = p->zoom / 100; int x0 = x - m->w * z / 2, y0 = y - m->h * z / 2;
            int end = MIN(m->h * z, SH - y0);
#define OFF(l) (int)(p->power * z * wave_of[(p->wave + (int)(8 * (l) / z)) & 255])
            /* A line at a time; at its own size, as many as go to the same place at once. */
            for (int l = MAX(0, -y0), n; l < end; l += n) { int off = OFF(l); n = 1; if (z == 1) while (l + n < end && OFF(l + n) == off) n++; if (z == 1) seen_blit(&s, x0 + off, y0 + l, l, n); else rdpq_tex_blit(&s, x0 + off, y0 + l, &(rdpq_blitparms_t){.t0 = l / z, .height = n, .scale_x = z}); }
        } else if (p->zoom == 100 && !p->turn) { int Y = (int)y - m->h / 2, t = MAX(0, -Y); seen_blit(&s, (int)x - m->w / 2, Y + t, t, MIN(m->h - t, SH - Y - t)); }
        else rdpq_tex_blit(&s, x, y, &(rdpq_blitparms_t){.cx = m->w / 2, .cy = m->h / 2, .scale_x = p->zoom / 100, .scale_y = p->zoom / 100, .theta = -p->turn * 2 * M_PI / 256});
    }
}
void show_weather(void) {
    if (!weather) return;
    static const int many[3] = {20, 60, 100}; int n = many[MIN(2, weather_power)];
    rdpq_set_mode_standard(); rdpq_mode_combiner(RDPQ_COMBINER_FLAT); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY);
    if (weather >= 3) { int a = 30 + 30 * weather_power; rdpq_set_prim_color(weather == 3 ? in_tone(128, 128, 128, a) : in_tone(192, 160, 128, a)); rdpq_fill_rectangle(0, 0, SW, SH); return; }
    for (int i = 0; i < n; i++) {
        drop_t *q = &drops[i]; if (q->t <= 0 || q->t > 30) continue;
        if (weather == 1) { if (q->t > 12) continue; rdpq_set_prim_color(in_tone(255, 255, 255, (5 + weather_power) * q->t)); for (int k = 0; k < 6; k++) { int x = (q->x + 5 - k + SW) % SW, y = (q->y + 4 * k) % SH; rdpq_fill_rectangle(x, y, x + 1, y + 4); } }
        else { rdpq_set_prim_color(in_tone(255, 255, 255, MIN(255, (6 + weather_power) * q->t))); int x = (q->x + SW) % SW, y = q->y % SH; rdpq_fill_rectangle(x, y, x + 2, y + 2); }
    }
}
void anim_draw_at(int id, int frame, int x, int y) {
    const anim_t *a = anim_get(id); if (!a || frame >= a->n_frames) return; const image_t *m = anim_sheet(a->sheet); if (!m) return;
    const aframe_t *f = (const aframe_t *)AT(anims, a->frames) + frame; const cell_t *c = AT(anims, f->cells); surface_t s = surface_make((void *)m->pix, FMT_CI8, m->w, m->h, m->stride);
    for (int i = 0; i < (int)f->n; i++, c++) {
        int alpha = 255 * (100 - c->tr) / 100, sx = c->cell % 5 * 96, sy = c->cell / 5 * 96; if (alpha <= 0 || !c->zoom || sy + 96 > m->h || sx + 96 > m->w) continue; float z = c->zoom / 100.f;
        blend(alpha); rdpq_tex_upload_tlut(tint_pal(m, c->r, c->g, c->b, c->s, true), 0, 256);
        rdpq_tex_blit(&s, x + c->x - 48 * z, y + c->y - 48 * z, &(rdpq_blitparms_t){.s0 = sx, .t0 = sy, .width = 96, .height = 96, .scale_x = z, .scale_y = z});
    }
}
void anim_draw(int cx, int cy) {
    if (!an.id) return; const anim_t *a = anim_get(an.id); int f = an.frame / 2;
    if (an.everywhere) { for (int j = -1; j < 2; j++) for (int i = -1; i < 2; i++) anim_draw_at(an.id, f, SW / 2 + SW * i, SH / 2 + SH * j); return; }
    if (a->screen) { anim_draw_at(an.id, f, SW / 2, SH / 2); return; }
    if (an.on) anim_draw_at(an.id, f, on_x(an.on) + cam_x - cx + 8, on_y(an.on) + cam_y - cy + 16 - 12 + (a->place == 0 ? -12 : a->place == 2 ? 12 : 0));
}
