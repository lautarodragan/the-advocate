/* The game's state and the map one is on: which page each event shows, and
 * whose turn it is to run. */
#include <malloc.h>
#include "db.h"
const game_t *game; const map_t *map; const chipset_t *chipset; static const uint8_t *chipsets;
chara_t hero, *events; int n_events, frames;
int tally[5]; uint8_t switches[5001]; int32_t vars[5001]; uint16_t items[1000]; int gold, party[4], n_party, timer_left; bool timer_on, must_refresh;
bool menu_ok = true; interp_t scene; static interp_t **parallel, **common_run;   /* one for each event that has a page that runs beside, and for each such common event: the rest have none, for a town of a thousand events has no room for a thousand */

const common_t *common_event(int id) { return id < 1 || id > game->n_common ? NULL : (const common_t *)AT(game, game->common) + id - 1; }

static bool holds(const page_t *p) {
    if (p->flags & 1 && !switches[p->switch_a]) return false;
    if (p->flags & 2 && !switches[p->switch_b]) return false;
    if (p->flags & 4) {                              /* RM2k asks only whether there is that much; 2003, as its page says */
        int v = vars[p->var], w = p->value; switch (game->newer == 2 ? p->compare : 1) { case 0: if (v != w) return false; break; case 2: if (v > w) return false; break; case 3: if (v <= w) return false; break; case 4: if (v >= w) return false; break; case 5: if (v == w) return false; break; default: if (v < w) return false; }
    }
    if (p->flags & 8 && !items[p->item]) return false;
    if (p->flags & 16) { bool in = false; for (int i = 0; i < n_party; i++) in |= party[i] == p->actor; if (!in) return false; }
    if (p->flags & 32 && timer_left / 60 > p->timer) return false;
    if (p->flags & 64 && clock2.left / 60 > p->timer2) return false;
    return true;
}
int n_bump, n_auto;                                  /* how many start on touching the hero, and by themselves */
extern uint8_t quiet[4096]; extern bool called; void wake(const chara_t *c);
static int page_stop(const page_t *p) { return p->freq >= 8 ? 0 : 1 << ((p->move == 6 ? 8 : 9) - p->freq); }
static void count(const page_t *p, int by) { if (p && p->n_cmds) { if (p->trigger == 2) n_bump += by; if (p->trigger == 3) n_auto += by; } }
/* The switches and the variables the map's pages ask for: a change in any other
 * changes no page, and forty cars that each write down where they are do not
 * have every page looked at again forty times a frame. */
static uint8_t asked_sw[5001 / 8 + 1], asked_var[5001 / 8 + 1];
static void ask(uint8_t *of, int n) { n = n < 0 || n > 5000 ? 0 : n; of[n >> 3] |= 1 << (n & 7); }
static bool asked(const uint8_t *of, int a, int b) { for (int n = MAX(0, a); n <= MIN(5000, b); n++) if (of[n >> 3] >> (n & 7) & 1) return true; return false; }
void changed_switches(int a, int b) { if (asked(asked_sw, a, b)) must_refresh = true; }
void changed_vars(int a, int b) { if (asked(asked_var, a, b)) must_refresh = true; }
static void pages_ask(void) {
    memset(asked_sw, 0, sizeof asked_sw); memset(asked_var, 0, sizeof asked_var); const event_t *e = AT(map, map->events);
    for (int i = 0; i < n_events; i++) { const page_t *p = AT(map, e[i].pages); for (int k = 0; k < e[i].n_pages; k++) { if (p[k].flags & 1) ask(asked_sw, p[k].switch_a); if (p[k].flags & 2) ask(asked_sw, p[k].switch_b); if (p[k].flags & 4) ask(asked_var, p[k].var); } }
}
static void show_page(chara_t *c, const page_t *p, bool first) {
    count(c->page, -1); count(p, 1); wake(c);
    const page_t *was = c->page; c->page = p; c->starting = false;
    if (!p) { c->sheet = -1; c->tile = -1; c->layer = SAME; c->through = true; c->forced = false; return; }
    c->sheet = p->look == 1 ? p->sheet : -1; c->index = p->index; c->tile = p->look == 2 ? event_tile(p) : -1;
    c->layer = p->layer; c->speed = p->speed; c->freq = c->page_freq = p->freq; c->anim = p->anim; c->no_overlap = p->no_overlap;
    c->transparency = p->translucent ? 3 : 0; c->through = c->passes;
    /* It turns only if the page says another way or another step than the one
     * before; one whose looks are fixed always faces its page's way. */
    if (first || (!c->left && (!was || was->dir != p->dir || was->pattern != p->pattern))) c->dir = c->face = p->dir;
    if (c->locked || p->anim >= 2) c->face = p->dir;
    if (!was || p->anim >= 4) c->pattern = p->anim >= 4 || first ? p->pattern : 1; if (first || !was) { c->count = 0; c->stop = 0; c->locked = c->still = false; }
    c->page_dir = p->dir; c->max_stop = page_stop(p);
    /* The step of its walk it was at is kept if the new page walks the same orders. */
    bool same = was && was->n_route == p->n_route; const uint32_t *a = was ? AT(map, was->route) : NULL, *b = AT(map, p->route); for (int i = 0; same && i < p->n_route; i++) same = a[i] >> 24 == b[i] >> 24; if (!same) c->own_at = 0;
}
void pages_refresh(void) {
    must_refresh = false;
    for (int i = 0; i < n_events; i++) {
        chara_t *c = &events[i]; const page_t *p = NULL, *all = AT(map, c->ev->pages);
        if (!c->erased) for (int k = c->ev->n_pages - 1; k >= 0 && !p; k--) if (holds(&all[k])) p = &all[k];
        if (p == c->page) continue;
        if (parallel[i] && (p || c->erased)) parallel[i]->on = false;   /* one left with no page goes on as far as its next wait, as in RM2k */
        show_page(c, p, false);
    }
}
void hero_look(void) {
    hero.layer = SAME; hero.tile = -1; if (!hero.speed) { hero.speed = 4; hero.freq = 8; hero.pattern = 1; }
    if (aboard >= 0) { hero.sheet = boat[aboard].sheet; hero.index = boat[aboard].index; hero.transparency = 0; hero.anim = 1; return; }
    if (!n_party) { hero.sheet = -1; return; } const man_t *m = &men[party[0]]; hero.sheet = m->sheet; hero.index = m->sheet_index; hero.transparency = m->faint ? 3 : 0;
}
const chipset_t *chipset_row(int id) { return (const chipset_t *)(chipsets + 4) + MAX(0, MIN((int)*(const uint32_t *)chipsets - 1, id)); }
int chipset_now(void) { return chipset - (const chipset_t *)(chipsets + 4); }
static map_t *carried[32]; static int n_carried;
/* Whether somebody still walks a route written in that map's file. */
static bool walks_by(const map_t *m) {
    const char *a = (const char *)m, *b = a + malloc_usable_size((void *)m); if (hero.forced && (const char *)hero.route >= a && (const char *)hero.route < b) return true;
    if (scene.on) for (int i = 0; i <= scene.depth; i++) if (scene.stack[i].base == m) return true;
    for (int k = 0; common_run && k <= game->n_common; k++) if (common_run[k] && common_run[k]->on) for (int i = 0; i <= common_run[k]->depth; i++) if (common_run[k]->stack[i].base == m) return true;   /* a common event may have called a page of that map's */
    for (int i = 0; i < n_events; i++) if (events[i].forced && (const char *)events[i].route >= a && (const char *)events[i].route < b) return true;
    return false;
}
/* What a scene brought from other maps goes when it is over, and nobody follows it any more. */
static void carried_free(void) { int k = 0; for (int i = 0; i < n_carried; i++) { if (walks_by(carried[i])) carried[k++] = carried[i]; else free(carried[i]); } n_carried = k; }
/* Where in a file of the game something is, and back: a scene, a route. The
 * file is the game's own, -1, or a map's, by its number: this one or one that
 * a scene came from. */
static void io_place(const void **p) {
#define IN(m) ((const char *)*p >= (const char *)(m) && (const char *)*p < (const char *)(m) + malloc_usable_size((void *)(m)))
    int16_t file = -2; int32_t off = 0; const void *base = NULL;
    if (io_writing && *p) { if (IN(game)) base = game, file = -1; else if (IN(map)) base = map, file = map->id; else for (int i = 0; i < n_carried; i++) if (IN(carried[i])) base = carried[i], file = carried[i]->id; if (base) off = (const char *)*p - (const char *)base; }
    IO(file); IO(off); if (io_writing) return; *p = NULL; if (file == -2) return;
    if (file == -1) base = game; else if (file == map->id) base = map; else { int size; for (int i = 0; i < n_carried; i++) if (carried[i]->id == file) base = carried[i]; if (!base && n_carried < 32) { map_t *m = load("map%04d.bin", file, &size); if (m) base = carried[n_carried++] = m; } }
    if (base) *p = (const char *)base + off;
}
static void io_run(interp_t *in) {
    IO(in->on); if (!in->on) return; IO(in->depth); IO(in->wait); IO(in->wait_routes); IO(in->by_key); IO(in->key_wait); IO(in->key_var); IO(in->key_n); IO(in->branch); io_place((const void **)&in->key_p); if (in->depth < 0 || in->depth > 23) { in->on = false; return; }
    for (int i = 0; i <= in->depth; i++) { frame_t *f = &in->stack[i]; io_place(&f->base); io_place((const void **)&f->cmds); IO(f->n); IO(f->at); IO(f->event); if (!f->base || !f->cmds) in->on = false; }
}
static void io_runs(interp_t **all, int n) { static interp_t none; int i = -1; if (io_writing) { for (i = 0; i < n; i++) if (all[i] && all[i]->on) { IO(i); io_run(all[i]); } i = -1; IO(i); return; } for (;;) { IO(i); if (i < 0 || i >= n) return; io_run(all[i] ? all[i] : &none); } }
static void io_route(chara_t *c) { IO(c->forced); if (!c->forced) return; io_place((const void **)&c->route); IO(c->n_route); IO(c->at); IO(c->repeat); IO(c->skippable); if (!c->route) c->forced = false; }
/* What differs from how the map has it, which is little: the rest is zeros. */
static void io_past(void *p, const void *was, int n) { uint8_t *a = p, d; const uint8_t *b = was; for (int i = 0; i < n; i++) { d = a[i] ^ b[i]; IO(d); a[i] = d ^ b[i]; } }
void hero_io(void) { io(&hero.x, (char *)&hero.freq + sizeof(int) - (char *)&hero.x); IO(hero.transparency); IO(hero.hidden); }
void map_io(void) {
    extern bool io_old;
    for (int i = 0; i < n_events; i++) {
        chara_t *c = &events[i], was = {0}; const page_t *all = AT(map, c->ev->pages); int8_t k = c->page ? c->page - all + 1 : 0; IO(k); if (k > c->ev->n_pages) return; count(c->page, -1); c->page = k ? &all[k - 1] : NULL; count(c->page, 1);
        was.x = was.from_x = c->ev->x; was.y = was.from_y = c->ev->y; was.sheet = was.tile = -1; was.layer = SAME; if (c->page) { const page_t *p = c->page; was.dir = was.face = p->dir; was.sheet = p->look == 1 ? p->sheet : -1; was.index = p->index; was.tile = p->look == 2 ? event_tile(p) : -1; was.pattern = 1; was.layer = p->layer; was.speed = p->speed; was.freq = was.page_freq = p->freq; was.anim = p->anim; }
        /* A town of a thousand events has eleven bytes for each: what follows from
         * its page is not told, nor how long one that stays there has been so. */
        if (!io_old) { const page_t *p = c->page; was.through = !p; if (p) { was.max_stop = page_stop(p); was.page_dir = p->dir; was.transparency = p->translucent ? 3 : 0; was.no_overlap = p->no_overlap; } if (io_writing && i < (int)sizeof quiet && quiet[i]) c->stop = c->count = 0; }
        io_past(&c->x, &was.x, (char *)&c->anim + sizeof(int) - (char *)&c->x); io_past(&c->own_at, &was.own_at, 3 * sizeof(int)); io_route(c);
    }
    IO(hero.through); IO(hero.passes); IO(hero.locked); IO(hero.page_freq); io_route(&hero); io_run(&scene); io_runs(parallel, n_events); io_runs(common_run, game->n_common + 1);
}
extern bool fresh; static int arrivals; void anim_stop(void);
static bool event_beside(int i) { const event_t *e = (const event_t *)AT(map, map->events) + i; const page_t *p = AT(map, e->pages); for (int k = 0; k < e->n_pages; k++) if (p[k].trigger == 4) return true; return false; }
static bool common_beside(int i) { return i && common_event(i)->trigger == 4; }
/* Zeros; and if there is no room for them, once more without the drawings that are only kept in case. */
static void *room_for(size_t n) { void *p = calloc(1, n); if (p) return p; extern void screen_rest(void); rspq_wait(); screen_rest(); anim_sheet(-1); p = calloc(1, n); debugf("TIGHT the map's %d: %s\n", (int)n, p ? "in the end" : "does not fit"); return p; }
static interp_t **runs_for(int n, bool (*has)(int)) {  /* all in one piece: who there is, and then theirs */
    int k = 0; for (int i = 0; i < n; i++) k += has(i); int head = (n + 2) & ~1; interp_t **all = room_for(head * sizeof *all + k * sizeof(interp_t)), *next = (interp_t *)(all + head);
    for (int i = 0; i < n; i++) if (has(i)) all[i] = next++;
    return all;
}
void map_load(int id, int x, int y, int dir) {
    static map_t *held; static chara_t *held_events; static interp_t **held_runs; int size;
    rspq_wait();                                     /* nobody is drawing what goes */
    bool same = map && map->id == id;
    fresh = true; arrivals++; extern int fight_steps; if (!same) fight_steps = -1;
    if (!same) {
        extern int n_swaps; n_swaps = 0; map_t *next = load("map%04d.bin", id, &size); if (!next) { missing("map", id); return; }
        /* A scene goes on after a teleport with its own map's commands: that
         * file stays until it ends. */
        n_events = 0; bool wanted = held && walks_by(held);   /* or whoever runs beside, or the hero, if they were on their way */
        if (wanted) { if (n_carried < 32) carried[n_carried++] = held; } else free(held);
        /* On another map "this event" is nobody: what a scene does to itself after a teleport is not done to whoever has its number here. */
        for (int i = 0; i <= scene.depth; i++) scene.stack[i].event = 0;
        for (int k = 0; common_run && k <= game->n_common; k++) if (common_run[k]) for (int i = 0; i <= common_run[k]->depth; i++) common_run[k]->stack[i].event = 0;
        HEAP("map loaded"); held = next;
        anim_stop(); free(held_events); free(held_runs);   /* an animation is over somebody of the map that goes */
        map = held; chipset = chipset_row(map->chipset); n_events = map->n_events;
        events = held_events = room_for((n_events + 1) * sizeof *events); parallel = held_runs = runs_for(n_events, event_beside);
        HEAP("events made"); const event_t *ev = AT(map, map->events);
        for (int i = 0; i < n_events; i++) { chara_t *c = &events[i]; if (i < (int)sizeof quiet) quiet[i] = 0; c->ev = &ev[i]; c->id = ev[i].id; c->x = ev[i].x; c->y = ev[i].y; c->page = (void *)1; }
        for (int i = 0; i < n_events; i++) events[i].page = NULL;
        n_bump = n_auto = 0; pages_ask();
        pages_refresh(); HEAP("pages");
        for (int i = 0; i < n_events; i++) if (!events[i].page) show_page(&events[i], NULL, true);
    }
    extern void hero_arrives(void); hero_arrives(); hero.x = x; hero.y = y; hero.left = 0; hero.jumping = false; if (dir >= 0) hero.dir = hero.face = dir;
    /* Whoever was on their way goes on: a teleport does not end the hero's
     * route, which may be the one that lets them stop walking through walls.
     * The camera comes back to them only on another map; held, it stays held. */
    extern void camera_new(void); camera_new(); if (!same) { extern void camera_here(void); pan_x = pan_y = pan_to_x = pan_to_y = 0; camera_here(); }
    hero_look();                                     /* a teleport gives the hero their own looks back, whatever a route put on them */
    if (!same) { pics_erase(); flash = 0; flash_time = 0; HEAP("before screen_map"); screen_map(); HEAP("screen_map"); if (map->music) song_play(map->song, map->volume, map->tempo, 0); HEAP("song"); }
    extern void screen_ready(void); if (!same) screen_ready();
#ifdef PLAY
    extern volatile int play_map; play_map = id;     /* once it is all there */
#endif
}
const char *actor_name(int id) { return id < 1 || id > 63 ? "" : men[id].name; }
void game_open(void) { int size; game = load("game.bin", 0, &size); chipsets = load("chipsets.bin", 0, &size); common_run = runs_for(game->n_common + 1, common_beside); }
void game_start(void) {
    for (int i = 1; i <= game->n_common; i++) if (common_run[i]) memset(common_run[i], 0, sizeof **common_run); memset(&hero, 0, sizeof hero);
    for (int i = 0; i < 4; i++) if (game->party[i]) party[n_party++] = game->party[i];
    hero.layer = SAME; hero.speed = 4; hero.freq = 8; hero.pattern = 1; hero.dir = hero.face = DOWN; hero.tile = -1; hero_look();
    extern bool start_debug; extern int dbg_speed; if (start_debug) { dbg_speed = 0; map_load(game->debug[0], game->debug[1], game->debug[2], DOWN); return; }
    map_load(game->map, game->x, game->y, DOWN);
}
clock2_t clock2; extern bool timer_shown, timer_fights, fighting; void timer_tick(void) {
    if (clock2.on && (clock2.fights || !fighting) && clock2.left > 0) { clock2.left--; if (clock2.left % 60 == 59) must_refresh = true; if (clock2.left < 60) clock2.on = clock2.shown = false; }
    if (timer_on && (timer_fights || !fighting) && timer_left > 0) { timer_left--; if (timer_left % 60 == 59) must_refresh = true; if (timer_left < 60) timer_on = timer_shown = false; } }
/* Before a map is seen its events that run beside do so once, in the black. */
void map_before(void) {
    const map_t *was = map; if (must_refresh) pages_refresh();
    for (int i = 0; i < n_events && map == was; i++) { chara_t *c = &events[i]; if (c->page && c->page->trigger == 4) { if (!parallel[i]->on) run_start(parallel[i], map, AT(map, c->page->cmds), c->page->n_cmds, c->id, false); if (!talking) run(parallel[i]); } }
}
bool fresh;   /* a map's first frame: its own scenes start before the hero can walk */
static void map_tick(void) {
    int came = arrivals;
    extern int face_sheet;
    extern bool back_to_title; extern int talked_at; frames++; if (talking) talked_at = frames;
    timer_tick();
    if (must_refresh) pages_refresh();
    const map_t *was = map;
    for (int i = 1; i <= game->n_common; i++) {
        const common_t *c = common_event(i);
        if (c->trigger != 4 || (c->asks && !switches[c->sw])) { if (common_run[i]) common_run[i]->on = false; continue; }
        if (!common_run[i]->on) run_start(common_run[i], game, AT(game, c->cmds), c->n, 0, false);
        run(common_run[i]); HEAP("common"); if (map != was) return;
    }
    for (int i = 0; i < n_events; i++) {
        if (i < (int)sizeof quiet && quiet[i] && !parallel[i]) continue;
        chara_t *c = &events[i];
        if (c->page && c->page->trigger == 4) {
            if (!parallel[i]->on) run_start(parallel[i], map, AT(map, c->page->cmds), c->page->n_cmds, c->id, false);
            run(parallel[i]); HEAP("parallel"); if (map != was) return;
        }
        chara_update(c);
    }
    HEAP("charas"); hero_update(); HEAP("hero");
    if (talking) { talk_update(); if (talking) { fresh = false; return; } }
    if (pressed.b && !scene.on && !hero.left && !hero.forced && menu_ok) { menu_main(); return; }
    /* When a scene ends the next one starts at once, as in RM2k: a frame in
     * between is one where the hero walks if the pad is held. One that starts
     * itself over and over is left for the next frame, and the hero stays. */
    for (int again = 0;; again++) {
        if (again && must_refresh) pages_refresh();   /* what the last one changed says which is next */
        if (!scene.on) {
            for (int i = 1; i <= game->n_common && !scene.on; i++) {
                const common_t *c = common_event(i);
                if (c->trigger == 3 && c->n && (!c->asks || switches[c->sw])) run_start(&scene, game, AT(game, c->cmds), c->n, 0, false);
            }
            bool found = false; if (called || n_auto) for (int i = 0; i < n_events && !scene.on; i++) {
                chara_t *c = &events[i];
                if (!c->page || !(c->starting || c->page->trigger == 3)) continue;
                c->starting = false; if (!c->page->n_cmds) continue;
                /* One that is talked to looks at the hero, and back when it ends. */
                if (c->by_key && c->page->trigger == 0 && !c->locked && c->anim != 2 && c->anim != 3 && c->anim != 4) c->face = (hero.face + 2) & 3;
                found = c->busy = true; run_start(&scene, map, AT(map, c->page->cmds), c->page->n_cmds, c->id, c->by_key);
            }
            if (!scene.on && !found) called = false;
            if (scene.on) face_sheet = -1;
        }
        if (!scene.on || again >= 8) break;
        run(&scene); HEAP("scene"); if (scene.on) break;
        face_sheet = -1;                              /* a face is its scene's: the next one does not find it there */
        if (n_carried) carried_free();
        if (!scene.on) for (int i = 0; i < n_events; i++) if (events[i].busy) { events[i].busy = false; if (events[i].page && !events[i].left && !events[i].locked && events[i].anim != 4) events[i].face = events[i].dir; }
        if (back_to_title) break;
    }
    if (arrivals == came) fresh = false;              /* not when the teleport was in this very tick */
#ifdef PLAY
    extern volatile int play_auto; int on_ = 0; for (int i = 0; i < n_events; i++) on_ |= events[i].page && events[i].page->trigger == 3 && events[i].page->n_cmds; play_auto = on_;
#endif
}
void map_update(void) { map_tick(); extern void teleport_put_off(void); teleport_put_off(); }
