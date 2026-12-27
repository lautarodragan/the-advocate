/* Three games, in the cartridge's 32 KB with a battery.
 *
 * A saved game is a run of bytes that one list of functions writes and reads,
 * in the same order, each for the part of the engine it knows: what is on
 * nobody's list is not saved. Most of it are zeros —switches, variables, what
 * a map has as it comes—, so it goes with each run of them counted. RM2k keeps
 * the scene halfway, whoever runs beside it, the pictures and where everybody
 * stands, and so do we; but only for the same data, `game->data`: with other
 * maps those would point at anything, and the game loads without them. */
#include "db.h"
#include <malloc.h>
#include <stddef.h>
#define SLOT 10912                                   /* three, and 32 bytes left for the settings */
#define NEW 0x524d3703                               /* another number when the order below changes */
#define NEW_2 0x524d3702                             /* until that evening: the boats after the map, where another ROM's data lost them */
#define NEW_1 0x524d3701                             /* 2026-12-27's first, which still loads: `io_old` */
#ifndef OLD
#define OLD 0 /* or 1, or 2 */                                      /* a test: saved as it was then */
#endif
extern bool song_now(int *n, int *volume, int *tempo), menu_ok, timer_shown, timer_fights, may_save;
static void setup(void) { static bool done; if (done) return; done = true; volatile uint32_t *pi = (uint32_t *)0xA4600000; pi[9] = 5; pi[10] = 12; pi[11] = 13; pi[12] = 2; }
static void get(int slot, void *to, int n) { setup(); data_cache_hit_writeback_invalidate(to, n); dma_read_raw_async(to, 0x08000000 + slot * SLOT, n); dma_wait(); data_cache_hit_invalidate(to, n); }
void sram_get(int at, void *to, int n) { setup(); data_cache_hit_writeback_invalidate(to, n); dma_read_raw_async(to, 0x08000000 + at, n); dma_wait(); data_cache_hit_invalidate(to, n); }
void sram_put(int at, void *from, int n) { setup(); data_cache_hit_writeback(from, n); dma_write_raw_async(from, 0x08000000 + at, n); dma_wait(); }

typedef struct { uint32_t magic, sum, n, pad; uint8_t b[SLOT - 16]; } __attribute__((aligned(16))) box_t;
static const uint32_t kinds[3] = {NEW, NEW_1, NEW_2}; static int io_kind; bool io_writing, io_old; static box_t *box; static int at_, zeros; static bool bad;
static void byte_(int b) { if (at_ < (int)sizeof box->b) box->b[at_++] = b; else bad = true; }
static int next_(void) { if (at_ < (int)box->n) return box->b[at_++]; bad = true; return 0; }
static void zeros_out(void) { if (zeros) { byte_(0); byte_(zeros); zeros = 0; } }
void io(void *p, int n) {
    uint8_t *b = p;
    if (io_writing) for (int i = 0; i < n; i++) { if (b[i]) { zeros_out(); byte_(b[i]); } else if (++zeros == 255) zeros_out(); }
    else for (int i = 0; i < n; i++) { if (zeros) { zeros--; b[i] = 0; } else if (!(b[i] = next_())) { zeros = next_() - 1; if (zeros < 0) zeros = 0; } }
}
static uint32_t sum_of(const box_t *x) { uint32_t a = 1, b = 0; for (int i = 0; i < (int)MIN(x->n, sizeof x->b); i++) { a = (a + x->b[i]) % 65521; b = (b + a) % 65521; } return b << 16 | a; }
/* People as what changed from how the game starts them. */
static void men_io(void) {
    static man_t now[64]; memcpy(now, men, sizeof now); party_start(); uint8_t *a = (uint8_t *)now, *b = (uint8_t *)men, d;
    if (io_old && io_writing) for (int i = 0; i < 64; i++) now[i].states_then = now[i].states;
    for (int i = 0; i < (int)sizeof now; i++) { if (io_old && i % sizeof *now >= MAN_THEN) continue; d = a[i] ^ b[i]; IO(d); a[i] = io_writing ? a[i] : d ^ b[i]; }
    if (io_old) for (int i = 0; i < 64; i++) { now[i].states = now[i].states_then; now[i].states_then = 0; }
    memcpy(men, now, sizeof now);
}
static void everything(slot_t *shown, bool whole) {
    extern void run_io(void), swaps_io(void), screen_io(void), pics_io(void), hero_io(void), map_io(void); extern bool events_go_on; extern int fight_steps, steps_walked;
    IO(*shown); uint32_t data = game->data; IO(data); IO(whole); int16_t m = map ? map->id : 0, x = hero.x, y = hero.y; IO(m); IO(x); IO(y);
    for (int i = 0; i < 5001; i += 8) { uint8_t k = 0; for (int j = 0; j < 8 && i + j < 5001; j++) k |= switches[i + j] << j; IO(k); for (int j = 0; j < 8 && i + j < 5001; j++) switches[i + j] = k >> j & 1; }
    IO(vars); IO(items); men_io(); IO(gold); IO(timer_left); IO(timer_on); IO(n_party); IO(party); IO(may_save); IO(menu_ok); IO(tally); IO(steps_walked);
    IO(face_sheet); IO(face_index); uint8_t side = face_right | face_turned << 1; IO(side); face_right = side & 1; face_turned = side >> 1 & 1; IO(box_place); IO(box_clear); IO(box_fixed); IO(events_go_on); int skin = ui_skin_now(); IO(skin); ui_skin(skin);
    int song, volume, tempo; bool on = song_now(&song, &volume, &tempo); if (!on) song = -1;
    if (!io_writing) { map = NULL; map_load(m, x, y, -1); }
    IO(song); IO(volume); IO(tempo); if (!io_writing) song_play(song, volume, tempo, 0); IO(sys_music); IO(fight_steps); IO(weather); IO(weather_power); IO(tone); run_io(); hero_io();
    swaps_io(); int chips = chipset_now(); IO(chips); if (!io_writing && chips != chipset_now()) chipset_change(chips); screen_io();
    if (!io_writing) must_refresh = hero.forced = hero.through = hero.passes = false; if (!io_kind) boats_io();   /* they point at nothing of the data */
    if (whole && data == game->data) { pics_io(); map_io(); if (!io_old) song_io(); if (io_kind == 2) boats_io(); } if (!io_writing) must_refresh = true;
}
static bool open_box(int slot) { if (!box) box = memalign(16, sizeof *box); if (!box) return false; sram_get(slot * SLOT, box, sizeof *box); at_ = zeros = 0; bad = io_writing = false; io_kind = box->magic == NEW_1 ? 1 : box->magic == NEW_2 ? 2 : 0; io_old = io_kind == 1; return (box->magic == kinds[io_kind]) && box->n <= sizeof box->b && box->sum == sum_of(box); }
static void close_box(void) { free(box); box = NULL; }

/* The games saved until 2026-12-27, which still load: what they had, in its place. */
#define VARS 400
#define ITEMS 512
#define MAGIC 0x524d3602
typedef struct { uint32_t magic, sum; int16_t map, x, y, dir; int32_t gold, timer; uint8_t n_party, party[4], hidden, may_save, timer_on; uint8_t sw[626]; int32_t vars[VARS]; uint8_t items[ITEMS]; uint8_t men[61][MAN_THEN]; } save_t;
static uint32_t sum(const save_t *s) { uint32_t a = 1, b = 0; const uint8_t *p = (const uint8_t *)s + 8; for (int i = 0; i < (int)sizeof *s - 8; i++) { a = (a + p[i]) % 65521; b = (b + a) % 65521; } return b << 16 | a; }
#define ROUND ((sizeof(save_t) + 15) & ~15)
static save_t *space(void) { return memalign(16, ROUND); }
typedef struct { uint32_t magic; int32_t song, volume, tempo; uint8_t menu, shown, fights, pad; int16_t steps; uint8_t pad2[10]; noise_t music[8]; uint8_t rain, rain_power, trans[6]; float tones[4]; } __attribute__((aligned(16))) more_t;   /* read whole lines of the cache */
static slot_t old_look(int slot) {
    slot_t o = {0}; save_t *s = space(); if (!s) return o; get(slot, s, ROUND);
    if (s->magic == MAGIC && s->sum == sum(s)) { o.there = true; o.n = s->n_party; if (o.n) { const man_t *m = (const man_t *)s->men[s->party[0] % 61]; memcpy(o.name, m->name, 14); o.level = m->level; o.hp = m->hp; } for (int i = 0; i < o.n && i < 4; i++) { o.face[i] = ((const man_t *)s->men[s->party[i] % 61])->face; o.index[i] = ((const man_t *)s->men[s->party[i] % 61])->face_index; } }
    free(s); return o;
}
static bool old_read(int slot) {
    save_t *s = space(); if (!s) return false; get(slot, s, ROUND); if (s->magic != MAGIC || s->sum != sum(s)) { free(s); return false; }
    gold = s->gold; timer_left = s->timer; timer_on = s->timer_on; n_party = s->n_party; for (int i = 0; i < 4; i++) party[i] = s->party[i]; may_save = s->may_save; for (int i = 0; i < 5001; i++) switches[i] = s->sw[i >> 3] >> (i & 7) & 1; memset(vars, 0, sizeof vars); for (int i = 0; i < VARS; i++) vars[i] = s->vars[i]; for (int i = 0; i < ITEMS; i++) items[i] = s->items[i];
    for (int i = 0; i < 61; i++) { memcpy(&men[i], s->men[i], MAN_THEN); men[i].states = men[i].states_then; } hero_look(); hero.hidden = s->hidden; int m = s->map, x = s->x, y = s->y, d = s->dir; free(s); map = NULL; hero.forced = hero.through = pan_locked = false; map_load(m, x, y, d); static more_t o __attribute__((aligned(16))); sram_get(slot * SLOT + ROUND, &o, sizeof o); sys_music_reset(); extern int fight_steps; if (o.magic >= MAGIC + 3 && o.magic <= MAGIC + 4) fight_steps = o.steps; weather = 0; tone = (tone_t){100, 100, 100, 100, 100, 100, 100, 100, 0}; if (o.magic == MAGIC + 4) { extern int transition[6]; weather = o.rain; weather_power = o.rain_power; for (int i = 0; i < 6; i++) transition[i] = o.trans[i] >= 100 ? o.trans[i] - 100 : i < 2 ? o.trans[i] : sys->fades[i];   /* the first ones kept no fight's */ tone = (tone_t){o.tones[0], o.tones[1], o.tones[2], o.tones[3], o.tones[0], o.tones[1], o.tones[2], o.tones[3], 0}; } if (o.magic >= MAGIC + 2 && o.magic <= MAGIC + 4) memcpy(sys_music, o.music, sizeof sys_music); if (o.magic >= MAGIC + 1 && o.magic <= MAGIC + 4) { menu_ok = o.menu; timer_shown = o.shown; timer_fights = o.fights; song_play(o.song, o.volume, o.tempo, 0); }
    return true;
}

slot_t save_look(int slot) {
    slot_t o = {0}; if (open_box(slot)) IO(o); else o = old_look(slot); close_box(); return o;
}
/* 0, it was not saved, and what the slot had is still there; 2, it was, but for the scene. */
int save_write(int slot) {
    slot_t o = {.there = true, .n = n_party}; if (n_party) { man_t *m = &men[party[0] & 63]; memcpy(o.name, m->name, 14); o.level = m->level; o.hp = m->hp; }
    for (int i = 0; i < n_party && i < 4; i++) { o.face[i] = men[party[i] & 63].face; o.index[i] = men[party[i] & 63].face_index; }
    box = memalign(16, sizeof *box); if (!box) return 0; tally[SAVES]++; int whole;
    for (whole = 1; whole >= 0; whole--) {
        memset(box, 0, sizeof *box); at_ = zeros = 0; bad = false; io_kind = OLD; io_old = OLD == 1; io_writing = true; everything(&o, whole); zeros_out(); io_writing = false; if (!bad) break;
        debugf("SAVE is too much%s\n", whole ? ": without the scene" : "");
    }
    if (bad) { tally[SAVES]--; close_box(); return 0; }
    box->magic = kinds[OLD]; box->n = at_; box->sum = sum_of(box); uint32_t want = box->sum; int n = at_; sram_put(slot * SLOT, box, sizeof *box); bool ok = open_box(slot) && box->sum == want && box->n == n; close_box();
    debugf(ok ? "SAVED %d bytes of %d\n" : "SAVE did not hold: %d of %d\n", n, SLOT - 16); return !ok ? 0 : whole ? 1 : 2;
}
bool save_read(int slot) {
    if (!open_box(slot)) { close_box(); return old_read(slot); }
    extern void new_game(void); slot_t o; new_game(); everything(&o, false); if (bad) debugf("SAVE ends before its end\n"); close_box(); pressed = (joypad_buttons_t){0}; return true;
}
