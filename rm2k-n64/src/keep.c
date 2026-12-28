/* The sound in memory, for a console with 8 MB: a build of its own, -DSOUND_RAM,
 * to tell whether a noise on the console comes from bringing it off the
 * cartridge as it plays. The instruments, all of them, once; and at each map the
 * noises it may make: its events', the common events' they call or that start by
 * themselves, their routes' and animations', and the System's. What does not fit
 * is read as ever, and counted. A recording is always read as it goes. */
#include "rm2k.h"
#include <malloc.h>
#include <unistd.h>
int keep_wanted, keep_there, keep_bytes, keep_missed; bool keep_bank; int keep_bank_bytes;
#ifdef SOUND_RAM
#define LEAVE (1024 << 10)                           /* for what the map brings after */
#define PIECE 16384
extern int sound_size(int n); extern uint32_t sound_at(int n); extern int sounds_all(void); extern bool channel_reads(const void *p); extern int noise_sound(int n);
static uint8_t **here; static uint8_t *want, seen[5001 / 8 + 1]; static const void *from; static bool all8;
static bool room(int n) { heap_stats_t h; sys_get_heap_stats(&h); return h.used + n + LEAVE <= h.total; }
static void *bring(uint32_t at, int n) {
    n = (n + 15) & ~15; uint8_t *p = memalign(16, n); if (!p) return NULL; data_cache_hit_writeback_invalidate(p, n);
    for (int i = 0; i < n; i += PIECE) { dma_read(p + i, at + i, MIN(PIECE, n - i)); sound_update(); }
    return p;
}
const void *keep_start(uint32_t at, int n) { all8 = get_memory_size() >= 8 << 20; void *p = all8 && room(n) ? bring(at, n) : NULL; keep_bank = p; keep_bank_bytes = p ? n : 0; return p; }
const void *keep_noise(int n) { const void *p = here ? here[n] : NULL; if (!p) { keep_missed++; debugf("OFF THE ROM noise %d, wanted %d, %d bytes\n", n, want ? want[n] : -1, sound_size(n)); } return p; }
void keep_rest(void) { for (int i = 0; here && i < sounds_all(); i++) if (here[i] && !channel_reads(here[i])) { keep_bytes -= sound_size(i); keep_there--; free(here[i]); here[i] = NULL; } }
static void ask(int n) { if (n >= 0 && n < sounds_all()) want[n] = 1; }
static void ask_route(const uint32_t *r, int n) { for (int i = 0; i < n; i++) if (r[i] >> 24 == 35) ask(noise_sound((int16_t)r[i])); }
static void ask_cmds(const void *base, const cmd_t *c, int n) {
    for (int i = 0; i < n; i++, c++) {
        const int32_t *p = AT(base, c->params);
        if (c->code == 11550 && c->n) ask(p[c->n - 1]);
        else if (c->code == 11330 && c->n > 4) ask_route((const uint32_t *)p + 4, c->n - 4);
        else if (c->code == 11210 && c->n) { const anim_t *a = anim_get(p[0]); if (a) { const timing_t *t = AT(from, a->timings); for (int k = 0; k < a->n_timings; k++) ask(noise_sound(t[k].sound)); } }
        else if ((c->code == 12330 && c->n > 1 && p[0] == 0) || (c->code == 1005 && c->n)) {
            int id = p[c->code == 12330]; const common_t *k = common_event(id); if (!k || id > 5000 || seen[id >> 3] >> (id & 7) & 1) continue;
            seen[id >> 3] |= 1 << (id & 7); ask_cmds(game, AT(game, k->cmds), k->n);
        }
    }
}
void keep_map(void) {
    if (!all8) return; int n = sounds_all(); if (!here) { here = calloc(n, sizeof *here); want = malloc(n); } memset(want, 0, n); memset(seen, 0, sizeof seen); extern const void *anims_base(void); anim_get(1); from = anims_base();
    for (int i = 0; i < 12; i++) ask(sys->se[i].n);
    const event_t *e = AT(map, map->events); for (int i = 0; i < map->n_events; i++) { const page_t *q = AT(map, e[i].pages); for (int k = 0; k < e[i].n_pages; k++, q++) { ask_cmds(map, AT(map, q->cmds), q->n_cmds); ask_route(AT(map, q->route), q->n_route); } }
    for (int i = 1; i <= game->n_common; i++) { const common_t *k = common_event(i); if (k && (k->trigger == 3 || k->trigger == 4) && !(seen[i >> 3] >> (i & 7) & 1)) { seen[i >> 3] |= 1 << (i & 7); ask_cmds(game, AT(game, k->cmds), k->n); } }
    for (int i = 0; i < n; i++) if (here[i] && !want[i] && !channel_reads(here[i])) { keep_bytes -= sound_size(i); keep_there--; free(here[i]); here[i] = NULL; }
    keep_wanted = 0; for (int i = 0; i < n; i++) if (want[i]) { keep_wanted++; if (here[i]) want[i] = 0; }
    /* The shortest first: more of them fit, and they are the ones heard most. */
    while (true) {
        int k = -1; for (int i = 0; i < n; i++) if (want[i] && (k < 0 || sound_size(i) < sound_size(k))) k = i;
        if (k < 0 || !room(sound_size(k)) || !(here[k] = bring(sound_at(k), sound_size(k)))) break; want[k] = 0; keep_bytes += sound_size(k); keep_there++;
    }
}
#else
const void *keep_start(uint32_t at, int n) { return NULL; } const void *keep_noise(int n) { return NULL; } void keep_rest(void) {} void keep_map(void) {}
#endif
