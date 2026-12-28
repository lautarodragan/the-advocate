/* Who walks, and where they can: RM2k's rules. */
#include "db.h"
const int DX[8] = {0, 1, 0, -1, 1, 1, -1, -1}, DY[8] = {-1, 0, 1, 0, -1, 1, 1, -1};
static const int BIT[4] = {8, 4, 1, 2};
extern const kind_t *kinds; extern uint8_t quiet[4096]; extern bool called; void wake(const chara_t *c);

static int chip_of(int id) {                         /* a lower tile's place in the ChipSet's lists */
    if (id >= 5000) return 18 + id - 5000;
    if (id >= 4000) return 6 + (id - 4000) / 50;
    if (id >= 3000) return 3 + (id - 3000) / 50;
    return id / 1000;
}
static int id_at(int layer, int x, int y) { if (!kinds) return 10000; return kinds[((const uint16_t *)AT(map, map->cells))[(layer * map->h + y) * map->w + x]].id; }
bool tile_above(int kind) { int id = kinds[kind].id; return ((id >= 10000 ? chipset->upper[id - 10000] : chipset->lower[chip_of(id)]) & 0x30) != 0; }   /* a wall one goes behind is above too */
/* A tile of the map's drawing for another, wherever it is; until one leaves the map. */
extern int n_kinds;
static struct { int16_t upper, was, now; } swaps[32]; int n_swaps;   /* for a saved game */
void tile_swap(bool upper, int was, int now) {
    if (n_swaps < 32) { swaps[n_swaps].upper = upper; swaps[n_swaps].was = was; swaps[n_swaps++].now = now; }
    int from = -1, to = -1, base = upper ? 10000 : 5000; for (int k = 0; k < n_kinds; k++) { if (kinds[k].id == base + was) from = k; if (kinds[k].id == base + now) to = k; }
    if (from < 0) return; if (to < 0) { missing("tile", base + now); return; }
    uint16_t *c = (uint16_t *)AT(map, map->cells) + upper * map->w * map->h; for (int i = 0; i < map->w * map->h; i++) if (c[i] == from) c[i] = to;
}
void swaps_io(void) { int n = n_swaps; IO(n); for (int i = 0; i < MIN(n, 32); i++) { if (io_writing) IO(swaps[i]); else { int16_t s[3]; IO(s); tile_swap(s[0], s[1], s[2]); } } }
int terrain_at(int x, int y) { return x < 0 || y < 0 || x >= map->w || y >= map->h ? 1 : chipset->terrain[chip_of(id_at(0, x, y))]; }
/* How many of a character's thirty-two rows the ground hides by half. */
int bush_at(int x, int y) { int d = TERRAIN(terrain_at(x, y))->bush; return d == 1 ? 10 : d == 2 ? 16 : d >= 3 ? 32 : 0; }
static bool open_at(const chara_t *self, int bit, int x, int y) {
    if (x < 0 || y < 0 || x >= map->w || y >= map->h) return false;
    /* An event below drawn with a tile is the ground there. */
    int tile = -1;
    for (int i = 0; i < n_events; i++) { chara_t *e = &events[i]; if (e != self && e->page && !e->through && e->x == x && e->y == y && e->layer == BELOW && e->tile >= 0) tile = e->page->tile; }
    if (tile > 0 && !(chipset->upper[tile] & 0x10)) return chipset->upper[tile] & bit;
    int up = chipset->upper[id_at(1, x, y) - 10000];
    if (!(up & bit)) return false;
    int id = id_at(0, x, y), low = chipset->lower[chip_of(id)];
    /* A wall one goes behind: its lower edge is open, whatever its passages say. */
    if (!(up & 0x10)) return true;
    if (id >= 4000 && id < 5000 && low & 0x20) { int k = id % 50; if ((k >= 20 && k <= 23) || (k >= 33 && k <= 37) || k == 42 || k == 43 || k == 45 || k == 46) return true; }
    return low & bit;
}
static bool hits(const chara_t *a, const chara_t *b) {
    if (a->through || b->through) return false;
    if (a->id && b->id && (a->no_overlap || b->no_overlap)) return true;
    return a->layer == b->layer;
}
/* The boat and the ship: 0 and 1, wherever each was left; the one the hero is in, or is stepping into. */
chara_t boat[2]; int boat_map[2], aboard = -1, boarding = -1; static int speed_before, song_before[3];
static bool way(chara_t *c, int x, int y, int dir) {
    x = round_x(x); y = round_y(y); int nx = round_x(x + DX[dir]), ny = round_y(y + DY[dir]);
    if (nx < 0 || ny < 0 || nx >= map->w || ny >= map->h) return false;
    if (c->through) return true;
    if (c == &hero && aboard >= 0) { if (!(TERRAIN(terrain_at(nx, ny))->sails >> aboard & 1)) return false; }
    else if (!open_at(c, BIT[dir], x, y) || !open_at(c, BIT[(dir + 2) & 3], nx, ny)) return false;
    for (int i = 0; i < n_events; i++) if (&events[i] != c && events[i].page && events[i].x == nx && events[i].y == ny && hits(c, &events[i])) return false;
    for (int k = 0; k < 2; k++) if (k != aboard && boat_map[k] == map->id && boat[k].x == nx && boat[k].y == ny && c->layer == SAME) return false;
    return c == &hero || hero.x != nx || hero.y != ny || !hits(c, &hero);
}
static int towards(chara_t *c, chara_t *o) { int dx = o->x - c->x, dy = o->y - c->y; if (LOOP_X && abs(dx) > map->w / 2) dx += dx > 0 ? -map->w : map->w; if (LOOP_Y && abs(dy) > map->h / 2) dy += dy > 0 ? -map->h : map->h; return abs(dx) > abs(dy) ? (dx < 0 ? LEFT : RIGHT) : (dy < 0 ? UP : DOWN); }
static void look(chara_t *c, int dir) { c->dir = dir; if (!c->locked && c->anim < 2) { c->face = dir < 4 ? dir : c->face == LEFT || c->face == RIGHT ? (DX[dir] > 0 ? RIGHT : LEFT) : (DY[dir] > 0 ? DOWN : UP); } }
/* One that is talked to, or touched, looks to where the hero is —down, if they
 * are on it—, and back when its scene ends. */
static void starts(chara_t *e, bool key) { e->by_key = key; if (e->starting) return; e->starting = called = true; if (!e->locked && e->anim < 2) e->face = towards(e, &hero); }
bool walk(chara_t *c, int dir) {
    if (c->left) return true;
    look(c, dir); int x = c->x, y = c->y; bool ok;
    if (dir < 4) ok = way(c, x, y, dir);
    else {
        int v = DY[dir] < 0 ? UP : DOWN, h = DX[dir] < 0 ? LEFT : RIGHT;
        ok = (way(c, x, y, v) && way(c, x, y + DY[dir], h)) || (way(c, x, y, h) && way(c, x + DX[dir], y, v));
    }
    if (!ok) {
        /* Whoever is to start on touching the hero does as a step is stopped by
         * them, however they were walking: RM2k's CheckCollisonOnMoveFailure. */
        if (c != &hero && c->page && c->page->trigger == 2 && c->page->n_cmds && c->layer == SAME && !scene.on && round_x(x + DX[dir]) == hero.x && round_y(y + DY[dir]) == hero.y) { starts(c, false); c->stop = 0; }
        return false;
    }
    c->x = round_x(x + DX[dir]); c->y = round_y(y + DY[dir]); c->from_x = c->x - DX[dir]; c->from_y = c->y - DY[dir]; c->left = STEP; return true;   /* past an edge it comes from outside */
}
static int after_step(int f) { return f >= 8 ? 0 : 1 << (9 - f); }
static int after_turn(int f) { return f >= 8 ? 0 : 1 << (8 - f); }
static bool rests(chara_t *c) { return c->stop < c->max_stop; }

/* Where a jump may land: a tile open on some side, and nobody there. */
static bool lands(chara_t *c, int x, int y) {
    x = round_x(x); y = round_y(y);
    if (x < 0 || y < 0 || x >= map->w || y >= map->h) return false; if (c->through) return true; if (!open_at(c, 15, x, y)) return false;
    for (int i = 0; i < n_events; i++) if (&events[i] != c && events[i].page && events[i].x == x && events[i].y == y && hits(c, &events[i])) return false;
    return c == &hero || hero.x != x || hero.y != y || !hits(c, &hero);
}
static bool jump(chara_t *c, const uint32_t *r, int n, int *at) {
    int x = c->x, y = c->y, i = *at + 1, dir = c->dir;
    for (; i < n && r[i] >> 24 != 25; i++) {
        int k = r[i] >> 24;
        if (k < 8) dir = k; else if (k == 8) dir = rand() & 3; else if (k == 9) dir = towards(c, &hero); else if (k == 10) dir = (towards(c, &hero) + 2) & 3;
        else if (k >= 12 && k <= 15) { c->face = dir = k - 12; continue; } else if (k != 11) continue;
        x += DX[dir]; y += DY[dir];
    }
    if (i >= n) { *at = n - 1; return true; }        /* no end: RM2k leaves the route there */
    if (x != c->x || y != c->y) {
        look(c, abs(y - c->y) >= abs(x - c->x) ? (y < c->y ? UP : DOWN) : (x < c->x ? LEFT : RIGHT));   /* it turns, even if it cannot */
        if (!lands(c, x, y)) return false;
    } else c->dir = DOWN;                             /* one on the spot points down, though it looks the same way */
    int dx = x - c->x, dy = y - c->y; c->x = round_x(x); c->y = round_y(y); c->from_x = c->x - dx; c->from_y = c->y - dy; c->left = STEP; c->jumping = true; c->max_stop = after_step(c->freq); *at = i; return true;
}
/* The orders of a route, until one takes time. */
static void follow(chara_t *c, const uint32_t *r, int n, int *at, bool repeat, bool skippable, bool forced) {
    if (!n) { if (forced) { c->forced = false; c->freq = c->page_freq; } return; }
    for (int first = *at;;) {
        if (c->left || rests(c)) return;
        if (*at >= n) {
            if (!repeat) { if (forced) { c->forced = false; c->freq = c->page_freq; c->max_stop = after_step(c->freq); } return; }
            *at = 0; if (!first) return;
        }
        int k = r[*at] >> 24, a = r[*at] & 0xffffff, dir = c->dir, face = c->face;
        if (k <= 11) {
            int to = k < 8 ? k : k == 8 ? rand() & 3 : k == 9 ? towards(c, &hero) : k == 10 ? (towards(c, &hero) + 2) & 3 : c->dir;
            if (!walk(c, to)) { if (!skippable) return; c->dir = dir; c->face = face; }
            else if (k == 11) c->face = face;
            c->max_stop = after_step(c->freq);
        } else if (k <= 22) {
            int d = c->face;
            if (k <= 15) d = k - 12; else if (k == 16) d = (d + 1) & 3; else if (k == 17) d = (d + 3) & 3; else if (k == 18) d = (d + 2) & 3;
            else if (k == 19) d = (d + (rand() & 1 ? 1 : 3)) & 3; else if (k == 20) d = rand() & 3; else d = k == 21 ? towards(c, &hero) : (towards(c, &hero) + 2) & 3;
            c->dir = c->face = d; c->max_stop = after_turn(c->freq); c->stop = 0;
        } else switch (k) {
            case 23: c->max_stop = 20 + after_turn(c->freq); c->stop = 0; break;
            case 24: if (!jump(c, r, n, at) && !skippable) return; break;
            case 26: c->locked = true; break;
            case 27: c->locked = false; break;
            case 28: c->speed = MIN(c->speed + 1, 6); break;
            case 29: c->speed = MAX(c->speed - 1, 1); break;
            case 30: c->freq = MIN(c->freq + 1, 8); break;
            case 31: c->freq = MAX(c->freq - 1, 1); break;
            case 32: case 33: switches[in_(a, 5001)] = k == 32; changed_switches(a % 5001, a % 5001); break;
            case 34: c->sheet = (int16_t)(a >> 8); c->index = a & 255; c->tile = -1; break;
            case 35: noise_play((int16_t)a); break;
            case 36: c->through = c->passes = true; break;
            case 37: c->through = c->passes = false; break;
            case 38: c->still = true; break;
            case 39: c->still = false; break;
            case 40: c->transparency = MIN(c->transparency + 1, 7); break;
            case 41: c->transparency = MAX(c->transparency - 1, 0); break;
        }
        if (++*at == first) return;
    }
}
chara_t *who(int target, int self) {
    if (target == 10001) return &hero;
    if (target == 10002 || target == 10003) return &boat[target - 10002];
    if (target == 10005) target = self;
    for (int i = 0; i < n_events; i++) if (events[i].id == target) return &events[i];
    return NULL;
}
void route_force(chara_t *c, const cmd_t *cmd, const int32_t *p) {
    c->route = (const uint32_t *)p + 4; c->n_route = cmd->n - 4; c->at = 0; c->freq = p[1]; c->repeat = p[2]; c->skippable = p[3]; c->forced = true; c->max_stop = 0; wake(c);
}
bool routes_over(void) {
    if (hero.forced && !hero.repeat) return false;
    for (int i = 0; i < n_events; i++) if (events[i].page && events[i].forced && !events[i].repeat) return false;
    return true;
}
void routes_halt(void) { hero.forced = false; for (int i = 0; i < n_events; i++) events[i].forced = false; }

static void on_its_own(chara_t *c) {
    const page_t *p = c->page; if (!p || !p->move || rests(c)) return;
    int dir = c->dir, face = c->face, to;
    switch (p->move) {
    case 1: { int r = rand() % 10; if (r >= 8) { c->stop = c->max_stop ? rand() % c->max_stop : 0; return; } to = r < 3 ? dir : r < 5 ? (dir + 3) & 3 : r < 7 ? (dir + 1) & 3 : (dir + 2) & 3; break; }
    case 2: to = dir == UP || dir == DOWN ? dir : DOWN; break;
    case 3: to = dir == LEFT || dir == RIGHT ? dir : RIGHT; break;
    case 4: case 5: {
        /* In sight is on the screen or two tiles from it; one time of ten straight on, and one anywhere. */
        int sx = on_x(c) + 8, sy = on_y(c) + 16, r = rand() % 10; bool near = sx >= -32 && sx <= SW + 32 && sy >= -32 && sy <= SH + 32;
        to = !near || r == 1 ? rand() & 3 : r == 0 ? dir : p->move == 4 ? towards(c, &hero) : (towards(c, &hero) + 2) & 3; break; }
    default: follow(c, AT(map, p->route), p->n_route, &c->own_at, p->repeat, p->skippable, false); return;
    }
    if (!walk(c, to)) {
        if ((p->move == 2 || p->move == 3) && walk(c, (to + 2) & 3)) {}
        else if (c->starting || c->stop >= c->max_stop + 60) c->stop = 0;
        else { c->dir = dir; c->face = face; }
    }
    c->max_stop = after_step(c->freq); if (p->move == 1) c->max_stop = c->max_stop * (3 + rand() % 6) / 5;
}
bool events_go_on;                                   /* MessageOptions': the rest keep walking while a scene runs */
/* Of a town's hundreds of events most stand there: one that stays where it is,
 * whose step does not beat, is left alone until its page changes or a route is
 * given to it. It is a byte each, apart, for the cache's sake. */
uint8_t quiet[4096]; bool called;                    /* and whether somebody waits to start */
void wake(const chara_t *c) { if (c != &hero && c - events < (int)sizeof quiet) quiet[c - events] = 0; }
static void rest(const chara_t *c) { if (c != &hero && !c->left && !c->forced && (!c->page || !c->page->move) && c - events < (int)sizeof quiet) quiet[c - events] = 1; }
void chara_update(chara_t *c) {
    if (c != &hero && !c->page) { rest(c); return; }
    bool walks = c->left > 0;                        /* and not only turns, which also sets `stop` to 0 */
    /* RM2k's order: what comes next first, and then a step of it in the same
     * tick, so a cell takes as many ticks as its speed says and none more.
     * While a scene runs nobody walks their page's way, unless it says so. */
    static const int hop[7] = {0, 8, 12, 16, 24, 32, 64}; bool free_ = (events_go_on || !scene.on) && !c->busy;
    if (!c->left) {
        if (c->forced) follow(c, c->route, c->n_route, &c->at, c->repeat, c->skippable, true);
        if (!c->left && !c->forced && c != &hero && free_) on_its_own(c);
    }
    if (!c->left) { if (!c->stop || c->forced || free_) c->stop++; }
    else {
        walks = true; c->left -= c->jumping ? hop[c->speed] : 1 << (1 + c->speed); c->stop = 0;
        if (c->left <= 0) { c->left = 0; c->jumping = false; if (c->forced && c->at >= c->n_route && !c->repeat) { c->forced = false; c->freq = c->page_freq; c->max_stop = after_step(c->freq); } }   /* one whose last order was a step is over with it */
    }
    walks |= c->left > 0; if (c->still || c->jumping) { c->pattern = 1; c->count = 0; rest(c); return; }
    if (c->anim == 4) { rest(c); return; }
    static const int walk_f[7] = {12, 12, 10, 8, 6, 5, 4}, on_f[7] = {16, 16, 12, 10, 8, 7, 6}, spin_f[7] = {24, 24, 16, 12, 8, 6, 4};
    if (c->anim == 5) { if (++c->count >= spin_f[c->speed]) { c->face = (c->face + 1) & 3; c->count = 0; } return; }
    bool always = c->anim == 1 || c->anim == 3;
    if (always || walks || c->pattern == 0 || c->pattern == 2 || c->count < walk_f[c->speed] - 1) c->count++; else rest(c);
    if (c->count >= on_f[c->speed] || (walks && c->count >= walk_f[c->speed])) { c->pattern = (c->pattern + 1) & 3; c->count = 0; }
}
static bool touch(int x, int y, int triggers, bool same, bool key) {
    bool any = false; x = round_x(x); y = round_y(y);
    for (int i = 0; i < n_events; i++) { chara_t *e = &events[i]; if (e->page && e->x == x && e->y == y && (e->layer == SAME) == same && triggers >> e->page->trigger & 1 && e->page->n_cmds) { starts(e, key); any = true; } }
    return any;
}
bool map_fight(void);
/* What each step does to the party: poison and the like every so many, and a
 * floor that hurts. Nobody dies of it. */
int steps_walked;
static void step_hurts(void) {
    bool red = false; steps_walked++; const terrain_t *t = TERRAIN(terrain_at(hero.x, hero.y));
    for (int i = 0; i < n_party; i++) { man_t *m = &men[party[i]]; if (m->states & 1) continue;
        for (int s = 2; s < STATES; s++) if (m->states >> (s - 1) & 1) { const state_t *q = STATE(s); if (q->hp_steps > 0 && q->hp_map && steps_walked % q->hp_steps == 0 && q->hp_kind < 2) { man_hp(m, q->hp_kind ? q->hp_map : -(int)q->hp_map, false); red |= !q->hp_kind; } if (q->sp_steps > 0 && q->sp_map && steps_walked % q->sp_steps == 0 && q->sp_kind < 2) { man_sp(m, q->sp_kind ? q->sp_map : -(int)q->sp_map); red |= !q->sp_kind; } }
        if (t->damage && (t->damage < 0 || !man_weapon_flag(m, I_NO_FLOOR))) { man_hp(m, -t->damage, false); red |= t->damage > 0; } }
    if (red) { flash_rgb[0] = 31; flash_rgb[1] = flash_rgb[2] = 10; flash = 20; flash_time = 6; }
}
static bool by_foot, may_fight; extern bool ghosting; void hero_arrives(void) { by_foot = may_fight = false; }   /* put there and not walked: what is on that place does not start */
/* The tick a step ends, what is on the cell starts: at once, with a scene going
 * on too, which it waits for. Not half way through a route a command gave: a
 * staircase is a row of events, each with a route that ends past the last step. */
static void hero_stepped(void) {
    if (hero.forced) return;
    bool walked = by_foot; by_foot = false; if (walked && !ghosting) step_hurts();
    may_fight = !touch(hero.x, hero.y, 1 << 1 | 1 << 2, false, false) && walked;
}
static void through_step(void) { bool was = hero.through; hero.through = true; walk(&hero, hero.dir); hero.through = was; }
/* Into the one in front, or out of it to the land in front; and its song, if there is one. */
bool boat_on_off(void) {
    extern bool song_now(int *n, int *volume, int *tempo); if (hero.dir > 3) hero.dir = hero.face; int d = hero.dir, x = round_x(hero.x + DX[d]), y = round_y(hero.y + DY[d]);
    if (aboard < 0) {
        int k = 1; while (k >= 0 && !(boat_map[k] == map->id && boat[k].x == x && boat[k].y == y)) k--;
        if (k < 0 || hero.left || boarding >= 0 || !open_at(&hero, BIT[d], hero.x, hero.y)) return false;
        speed_before = hero.speed; if (!song_now(&song_before[0], &song_before[1], &song_before[2])) song_before[0] = -1; boarding = k; through_step();
        if (sys_music[4 + k].n >= 0) song_play(sys_music[4 + k].n, sys_music[4 + k].volume, sys_music[4 + k].tempo, 0);
        return true;
    }
    for (int i = 0; i < n_events; i++) if (events[i].page && events[i].x == x && events[i].y == y && events[i].layer == SAME) return false;
    if (!open_at(NULL, BIT[(d + 2) & 3], x, y)) return false;
    boat[aboard].face = boat[aboard].dir = LEFT; aboard = -1; hero.speed = speed_before; hero_look(); hero.anim = 0; through_step(); song_play(song_before[0], song_before[1], song_before[2], 0); return true;
}
/* It goes where the hero does while they are in it. */
void boat_follow(void) {
    if (boarding >= 0 && !hero.left) { aboard = boarding; boarding = -1; hero.speed = 4; hero.face = LEFT; hero_look(); }
    if (aboard >= 0) { chara_t *b = &boat[aboard]; boat_map[aboard] = map->id; b->x = b->from_x = hero.x; b->y = b->from_y = hero.y; b->dir = b->face = hero.face; }
    for (int k = 0; k < 2; k++) boat[k].pattern = frames / 12 & 3;
}
void boats_start(void) {
    int size; int16_t *b = load("boats.bin", 0, &size); aboard = boarding = -1; extern bool fight_waits; fight_waits = false; if (!b) return;
    for (int k = 0; k < 2; k++) { const int16_t *q = b + 5 * k; boat[k] = (chara_t){0}; boat_map[k] = q[0]; boat[k].x = boat[k].from_x = q[1]; boat[k].y = boat[k].from_y = q[2]; boat[k].sheet = q[3]; boat[k].index = q[4]; boat[k].tile = -1; boat[k].layer = SAME; boat[k].face = boat[k].dir = LEFT; } free(b);
}
void boats_io(void) {
    uint8_t there = 1; IO(there); if (!there) return;   /* a game saved before there were boats has them where they start */
    for (int k = 0; k < 2; k++) { int16_t q[5] = {boat_map[k], boat[k].x, boat[k].y, boat[k].sheet, boat[k].index}; IO(q); boat_map[k] = q[0]; boat[k].x = boat[k].from_x = q[1]; boat[k].y = boat[k].from_y = q[2]; boat[k].sheet = q[3]; boat[k].index = q[4]; }
    int8_t in = aboard; IO(in); aboard = in; boarding = -1; IO(speed_before); IO(song_before); IO(clock2); extern bool fight_waits; IO(fight_waits); if (!io_writing && aboard >= 0) hero_look();
}
static void hero_acts(void) {
    if (hero.left || scene.on || talking || hero.forced) return;
    if (may_fight) { may_fight = false; if (map_fight()) return; }
    extern int n_bump; if (n_bump && touch(hero.x, hero.y, 1 << 2, false, false)) return;
    if (called) for (int i = 0; i < n_events; i++) if (events[i].starting) return;
    int d = held.d_up || pad.stick_y > 40 ? UP : held.d_down || pad.stick_y < -40 ? DOWN : held.d_left || pad.stick_x < -40 ? LEFT : held.d_right || pad.stick_x > 40 ? RIGHT : -1;
    if (d >= 0) {
        extern int dbg_speed; bool ghost = hero.through; hero.through = ghost || ghosting; if (dbg_speed) hero.speed = dbg_speed; /* C up turns it on and off, C left while it is held: walks through everything, as RM2k's Ctrl in a test */
        by_foot = walk(&hero, d); if (!by_foot) touch(hero.x + DX[d], hero.y + DY[d], 1 << 1 | 1 << 2, true, false);
        hero.through = ghost;
    }
    if (!hero.left && pressed.a) {
        if (hero.dir > 3) hero.dir = hero.face;       /* after a slanting step, what is in front is where the hero looks */
        if (boat_on_off()) return;
        int x = hero.x + DX[hero.dir & 3], y = hero.y + DY[hero.dir & 3];
        touch(x, y, 1 << 1 | 1 << 2, true, true); touch(hero.x, hero.y, 1 << 0, false, true);
        for (int i = 0; i < 4 && !touch(x, y, 1 << 0, true, true); i++) {
            x = round_x(x); y = round_y(y); if (x < 0 || y < 0 || x >= map->w || y >= map->h || !(chipset->upper[id_at(1, x, y) - 10000] & 0x40)) break;
            x += DX[hero.dir & 3]; y += DY[hero.dir & 3];
        }
    }
}
void hero_update(void) { extern bool fresh; if (fresh) return;   /* a map's first tick is its scenes': one that sends the hero somewhere takes them where they came in, not a step into the way they had */
    hero_acts(); bool was = hero.left; chara_update(&hero); if (was && !hero.left) hero_stepped(); boat_follow(); }
