/* Three games, in the cartridge's 32 KB with a battery. */
#include "db.h"
#include <malloc.h>
/* A game with more variables, items or people than these does not fit: pack.py
 * says so and stops. */
#define VARS 400
#define ITEMS 512
#define SLOT 10912                                   /* three, and 32 bytes left for the picture's width */
#define MAGIC 0x524d3602
typedef struct { uint32_t magic, sum; int16_t map, x, y, dir; int32_t gold, timer; uint8_t n_party, party[4], hidden, may_save, timer_on; uint8_t sw[626]; int32_t vars[VARS]; uint8_t items[ITEMS]; man_t men[61]; } save_t;
_Static_assert(sizeof(save_t) <= SLOT, "a saved game does not fit its slot"); extern bool may_save;
static void setup(void) { static bool done; if (done) return; done = true; volatile uint32_t *pi = (uint32_t *)0xA4600000; pi[9] = 5; pi[10] = 12; pi[11] = 13; pi[12] = 2; }
static void get(int slot, void *to, int n) { setup(); data_cache_hit_writeback_invalidate(to, n); dma_read_raw_async(to, 0x08000000 + slot * SLOT, n); dma_wait(); data_cache_hit_invalidate(to, n); }
static void put(int slot, void *from, int n) { setup(); data_cache_hit_writeback(from, n); dma_write_raw_async(from, 0x08000000 + slot * SLOT, n); dma_wait(); }
void sram_get(int at, void *to, int n) { setup(); data_cache_hit_writeback_invalidate(to, n); dma_read_raw_async(to, 0x08000000 + at, n); dma_wait(); data_cache_hit_invalidate(to, n); }
void sram_put(int at, void *from, int n) { setup(); data_cache_hit_writeback(from, n); dma_write_raw_async(from, 0x08000000 + at, n); dma_wait(); }
static uint32_t sum(const save_t *s) { uint32_t a = 1, b = 0; const uint8_t *p = (const uint8_t *)s + 8; for (int i = 0; i < (int)sizeof *s - 8; i++) { a = (a + p[i]) % 65521; b = (b + a) % 65521; } return b << 16 | a; }
#define ROUND ((sizeof(save_t) + 15) & ~15)
static save_t *space(void) { return memalign(16, ROUND); }
slot_t save_look(int slot) {
    slot_t o = {0}; save_t *s = space(); get(slot, s, ROUND);
    if (s->magic == MAGIC && s->sum == sum(s)) { o.there = true; o.n = s->n_party; if (o.n) { man_t *m = &s->men[s->party[0] % 61]; memcpy(o.name, m->name, 14); o.level = m->level; o.hp = m->hp; } for (int i = 0; i < o.n && i < 4; i++) { o.face[i] = s->men[s->party[i] % 61].face; o.index[i] = s->men[s->party[i] % 61].face_index; } }
    free(s); return o;
}
/* What came after the first saved games goes past them in the slot, with a mark
 * of its own, so that those still load. */
typedef struct { uint32_t magic; int32_t song, volume, tempo; uint8_t menu, shown, fights, pad; int16_t steps; uint8_t pad2[10]; noise_t music[8]; uint8_t rain, rain_power, trans[6]; float tones[4]; } __attribute__((aligned(16))) more_t;   /* read whole lines of the cache */
_Static_assert(sizeof(more_t) % 16 == 0, "the console wants it so"); _Static_assert(ROUND + sizeof(more_t) <= SLOT, "no room past the saved game"); extern bool song_now(int *n, int *volume, int *tempo), menu_ok, timer_shown, timer_fights;
bool save_write(int slot) {
    static more_t m __attribute__((aligned(16))); int n_, v_, t_; memset(&m, 0, sizeof m); bool on_ = song_now(&n_, &v_, &t_); extern int fight_steps; m.steps = fight_steps; extern int transition[6]; m.rain = weather; m.rain_power = weather_power; for (int i = 0; i < 6; i++) m.trans[i] = 100 + transition[i]; m.tones[0] = tone.to_r; m.tones[1] = tone.to_g; m.tones[2] = tone.to_b; m.tones[3] = tone.to_s; m.magic = MAGIC + 4; memcpy(m.music, sys_music, sizeof m.music); m.song = on_ ? n_ : -1; m.volume = v_; m.tempo = t_; m.menu = menu_ok; m.shown = timer_shown; m.fights = timer_fights; sram_put(slot * SLOT + ROUND, &m, sizeof m);
    save_t *s = space(); memset(s, 0, ROUND); s->magic = MAGIC; s->map = map->id; s->x = hero.x; s->y = hero.y; s->dir = hero.face; s->gold = gold; s->timer = timer_left; s->timer_on = timer_on; s->n_party = n_party; for (int i = 0; i < 4; i++) s->party[i] = party[i]; s->hidden = hero.hidden; s->may_save = may_save;
    for (int i = 0; i < 5001; i++) if (switches[i]) s->sw[i >> 3] |= 1 << (i & 7);
    for (int i = 0; i < VARS; i++) s->vars[i] = vars[i];
    for (int i = 0; i < ITEMS; i++) s->items[i] = items[i];
    memcpy(s->men, men, sizeof s->men); s->sum = sum(s); put(slot, s, ROUND); uint32_t want = s->sum; get(slot, s, ROUND); bool ok = s->magic == MAGIC && s->sum == want && sum(s) == want; free(s); if (!ok) debugf("SAVE did not hold\n"); return ok;
}
bool save_read(int slot) {
    save_t *s = space(); get(slot, s, ROUND); if (s->magic != MAGIC || s->sum != sum(s)) { free(s); return false; }
    gold = s->gold; timer_left = s->timer; timer_on = s->timer_on; n_party = s->n_party; for (int i = 0; i < 4; i++) party[i] = s->party[i]; may_save = s->may_save; for (int i = 0; i < 5001; i++) switches[i] = s->sw[i >> 3] >> (i & 7) & 1; memset(vars, 0, sizeof vars); for (int i = 0; i < VARS; i++) vars[i] = s->vars[i]; for (int i = 0; i < ITEMS; i++) items[i] = s->items[i];
    memcpy(men, s->men, sizeof s->men); hero_look(); hero.hidden = s->hidden; int m = s->map, x = s->x, y = s->y, d = s->dir; free(s); map = NULL; hero.forced = hero.through = pan_locked = false; map_load(m, x, y, d); static more_t o __attribute__((aligned(16))); sram_get(slot * SLOT + ROUND, &o, sizeof o); sys_music_reset(); extern int fight_steps; if (o.magic >= MAGIC + 3 && o.magic <= MAGIC + 4) fight_steps = o.steps; weather = 0; tone = (tone_t){100, 100, 100, 100, 100, 100, 100, 100, 0}; if (o.magic == MAGIC + 4) { extern int transition[6]; weather = o.rain; weather_power = o.rain_power; for (int i = 0; i < 6; i++) transition[i] = o.trans[i] >= 100 ? o.trans[i] - 100 : i < 2 ? o.trans[i] : sys->fades[i];   /* the first ones kept no fight's */ tone = (tone_t){o.tones[0], o.tones[1], o.tones[2], o.tones[3], o.tones[0], o.tones[1], o.tones[2], o.tones[3], 0}; } if (o.magic >= MAGIC + 2 && o.magic <= MAGIC + 4) memcpy(sys_music, o.music, sizeof sys_music); if (o.magic >= MAGIC + 1 && o.magic <= MAGIC + 4) { menu_ok = o.menu; timer_shown = o.shown; timer_fights = o.fights; song_play(o.song, o.volume, o.tempo, 0); }
    return true;
}
