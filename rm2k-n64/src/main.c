#include <unistd.h>
#include <malloc.h>
#include "stamp.h"                                    /* STAMP, when it was built: tools/build.sh writes it */
#include "db.h"
void game_open(void);
joypad_buttons_t pressed, held; joypad_inputs_t pad; bool pad_up, pad_down, pad_left, pad_right; float cpu, all; const char *stamp = STAMP;
/* What comes compressed is undone by the CPU, in its cache: it goes to the
 * memory at once, where the graphics' chip looks for it. */
static void *asset(const char *name, int *size) {
    static uint32_t h[8] __attribute__((aligned(16))); uint32_t at = dfs_rom_addr(name + 5) & 0x1fffffff; data_cache_hit_invalidate(h, sizeof h); dma_read(h, at, sizeof h);
    extern void *unpack(const char *name, uint32_t at, int long_, const uint32_t *h, int *size); void *p = unpack(name, at, dfs_rom_size(name + 5), h, size); if (p) data_cache_hit_writeback(p, *size); return p; }
void *load(const char *fmt, int n, int *size) {
    sound_update();                                  /* a map brings many: what is ahead to be heard may not last them all */
    char name[40] = "rom:/"; snprintf(name + 5, sizeof name - 5, fmt, n); FILE *f = fopen(name, "rb"); if (!f) return NULL; fclose(f); void *p = asset(name, size); if (p || !*size) return p;
    /* No room, or none in one piece: what can come back from the cartridge
     * goes, and once more. */
    extern void screen_rest(void), keep_rest(void); screen_rest(); keep_rest(); anim_sheet(-1); p = asset(name, size); debugf("TIGHT %s of %d: %s\n", name, *size, p ? "in the end" : "does not fit"); return p;
}
void missing(const char *what, int n) {               /* once each */
    static struct { const char *what; int n; } said[64]; static int k;
    for (int i = 0; i < k; i++) if (said[i].what == what && said[i].n == n) return;
    if (k < 64) { said[k].what = what; said[k++].n = n; } debugf("MISSING %s %d (map %d)\n", what, n, map ? map->id : 0);
}
/* To a map, or to the next one, by the door the game uses most, with somebody
 * to walk with. For looking around. */
#ifndef TOUR_STOPS
#define TOUR_STOPS 331
#endif
void warp(int id);
static void hop_(int way, int id) {
    static uint32_t *doors; static int at = -1; int size; if (!doors) doors = load("doors.bin", 0, &size);
    int n = doors[0]; const uint16_t *d = (const uint16_t *)(doors + 1);
    if (at < 0) for (at = 0; map && at < n - 1 && d[3 * at] != map->id;) at++;
#ifdef TOUR_FROM
    static bool set; if (!set) { set = true; at = TOUR_FROM; }   /* a part of the tour: tools/check.sh runs them side by side */
#endif
    if (id) { for (int i = 0; i < n; i++) if (d[3 * i] == id) at = i; } else at = (at + n + way) % n; scene.on = talking = false;
    tone = (tone_t){100, 100, 100, 100, 100, 100, 100, 100, 0}; fade = fade_to = 0; hero.hidden = hero.through = hero.forced = pan_locked = false;
    /* Somebody has to walk, when nobody is there to be seen. */
    if (hero.sheet < 0) { party[0] = game->walker; n_party = 1; hero_look(); }
    hero.transparency = 0;
    map_load(d[3 * at], d[3 * at + 1], d[3 * at + 2], DOWN);
}
static void hop(int way) { hop_(way, 0); }
void warp(int id) { hop_(0, id); }
/* A television hides the sides of the picture, some sixteen pixels of each on
 * a real one: it is made narrower, by the chip that sends it out, which costs
 * nothing. The debug menu's Settings change the width and the height,
 * four lines more of each side at a time, and the cartridge keeps the one left. */
extern void sram_get(int at, void *to, int n), sram_put(int at, void *from, int n); static int narrow, shorter; extern bool mono; bool c_fires = true;   /* C down: whether it is A over and over, or turns that on for A */
static uint32_t tall;
static void width_set(void) { volatile uint32_t *vi = (uint32_t *)0xA4400000; int m = 16 * narrow; uint32_t from = (0x6c << 16 | 0x2ec) + (m << 16) - m; if (get_tv_type() == TV_PAL) from = (0x80 << 16 | 0x300) + (m << 16) - m; vi[9] = from; vi[12] = (1024 * SW + (640 - 2 * m) / 2) / (640 - 2 * m);
    if (!tall) tall = vi[10]; int top = (tall >> 16 & 1023) + 8 * shorter, end = (tall & 1023) - 8 * shorter; vi[10] = top << 16 | end; vi[13] = shorter ? (1024 * SH * 2 + (end - top) / 2) / (end - top) : (1024 * SH + 120) / 240;   /* whole, as libdragon has it */ }
static void width_load(void) { static uint32_t w[4] __attribute__((aligned(16))); sram_get(32752, w, 16); narrow = w[0] == 0x57494445 && w[1] < 5 ? w[1] : 2; shorter = w[0] == 0x57494445 && w[2] == 0x54414c4c && (w[3] & 255) < 5 ? w[3] & 255 : 0; c_fires = !(w[0] == 0x57494445 && w[2] == 0x54414c4c && w[3] >> 10 & 1);   /* bit 8 said it the other way round while the default was: left unread, so that a cartridge that kept only its picture's size has today's default */
    mono = w[0] == 0x57494445 && w[2] == 0x54414c4c && w[3] >> 9 & 1; width_set(); }
int picture_side(void) { return 8 * narrow; } int picture_top(void) { return 4 * shorter; }   /* what is left out of the picture's size, on each side */
void picture_size(int sides, int tops) { static uint32_t w[4] __attribute__((aligned(16))); narrow = MAX(0, MIN(4, narrow + sides)); shorter = MAX(0, MIN(4, shorter + tops)); width_set(); w[0] = 0x57494445; w[1] = narrow; w[2] = 0x54414c4c; w[3] = shorter | !c_fires << 10 | mono << 9; sram_put(32752, w, 16); }
/* One frame of whatever has the screen: the pad, the picture, the sound. */
bool nav_up, nav_down, nav_left, nav_right; bool back_to_title, may_save = true;
extern int dbg_fast; int fast_now = 1; int said_for; static char said[28]; extern bool dbg_ghost; bool dbg_fire, ghosting;   /* the last: whether the hero goes through walls now */
/* What a button has just changed, for a moment. */
void fast_say(void) { if (said_for > 0) { said_for--; rdpq_text_print(NULL, 1, 24, 52, said); } }
static void tell(const char *f, int v) { snprintf(said, sizeof said, f, v); said_for = 60; }
void poll(void) {
    joypad_poll(); pressed = joypad_get_buttons_pressed(JOYPAD_PORT_1); held = joypad_get_buttons_held(JOYPAD_PORT_1); joypad_inputs_t was = pad; pad = joypad_get_inputs(JOYPAD_PORT_1);
    pad_up = pad.stick_y > 40 && was.stick_y <= 40; pad_down = pad.stick_y < -40 && was.stick_y >= -40; pad_right = pad.stick_x > 40 && was.stick_x <= 40; pad_left = pad.stick_x < -40 && was.stick_x >= -40;
    fast_now = held.r ? 4 : held.l ? 2 : dbg_fast;     /* L and R, only while they are held */
#ifndef RELEASE                                        /* what is for looking into a game, or for going round it, is not in the ROM that is for playing it */
    if (pressed.z) numbers = !numbers;
    if (pressed.c_up) { dbg_ghost = !dbg_ghost; tell("through walls: %s", (int)(dbg_ghost ? "on" : "off")); }
    ghosting = dbg_ghost || held.c_left;              /* C left, only while it is held */
#endif
    if (c_fires) { if (held.c_down) held.a = 1; if (pressed.c_down) pressed.a = 1; }
    else if (pressed.c_down) { dbg_fire = !dbg_fire; tell("auto-fire A: %s", (int)(dbg_fire ? "on" : "off")); }
    /* With it on, A held is A pressed fifteen times a second; and so is C down, if it is set to. */
    static int fire; fire = (dbg_fire && held.a) || (c_fires && held.c_down) ? fire + 1 : 0; if (fire && fire % 4 == 0) pressed.a = 1;
   
    static int long_; bool any = held.d_up || held.d_down || held.d_left || held.d_right || abs(pad.stick_x) > 40 || abs(pad.stick_y) > 40; long_ = any ? long_ + 1 : 0; bool again = long_ > 20 && long_ % 5 == 0;
    pressed.d_up |= pad_up; pressed.d_down |= pad_down; pressed.d_left |= pad_left; pressed.d_right |= pad_right; pad_up = pad_down = false;
    nav_up = pressed.d_up || (again && (held.d_up || pad.stick_y > 40)); nav_down = pressed.d_down || (again && (held.d_down || pad.stick_y < -40)); nav_left = pressed.d_left || (again && (held.d_left || pad.stick_x < -40)); nav_right = pressed.d_right || (again && (held.d_right || pad.stick_x > 40));
}
static uint32_t shown;
#ifdef LOG
static uint32_t spent[3], n_spent;
#endif
void present(void (*draw)(void)) {
    static int gone; if (fast_now > 1 && ++gone % fast_now) { pressed = (joypad_buttons_t){0}; nav_up = nav_down = nav_left = nav_right = pad_up = pad_down = false; return; }   /* the debug menu's speed: some frames are not shown */
    surface_t *to = display_get(); rdpq_attach(to, NULL); draw(); if (numbers) rdpq_text_print(NULL, 1, 24, 64, STAMP); fast_say(); rdpq_detach_show(); sound_update(); shown = get_ticks(); poll(); }
void wait_frames(int n, void (*draw)(void)) { while (n-- > 0) present(draw); }
#ifdef HEAPS
/* The memory's blocks, one after another as the C library keeps them; at the
 * first that makes no sense it says which came before and what is there. */
void heap_look(const char *where) {
    static bool said; static const char *was = "the start"; extern char *__malloc_sbrk_base; uint32_t *c = (uint32_t *)__malloc_sbrk_base, *old[8] = {0}, *end = (uint32_t *)sbrk(0); int k = 0; if (said || !c) return;
    while (c < end) {
        uint32_t n = c[1] & ~3u; if (n >= 16 && !(n & 7) && (uint32_t *)((char *)c + n) <= end) { old[k++ & 7] = c; c = (uint32_t *)((char *)c + n); continue; }
        said = true; debugf("HEAP broken at %p, seen after %s, whole after %s\n", c, where, was); for (int i = 0; i < 8; i++) { uint32_t *o = old[(k + i) & 7]; if (o) debugf("  block %p of %lu: %08lx %08lx %08lx %08lx\n", o, o[1] & ~3u, o[2], o[3], o[4], o[5]); }
        for (int i = -16; i < 16; i += 4) debugf("  %p: %08lx %08lx %08lx %08lx, in memory %08lx %08lx\n", c + i, c[i], c[i + 1], c[i + 2], c[i + 3], ((uint32_t *)UncachedAddr(c))[i], ((uint32_t *)UncachedAddr(c))[i + 1]); return;
    }
    was = where;
}
#endif
#ifdef PLAY
#ifndef PLAY_MAP
#error "-DPLAY wants -DPLAY_MAP, -DPLAY_X and -DPLAY_Y: somewhere quiet to be sent from"
#endif
volatile int play_map, play_from_start, play_ready, play_ask[4], play_tough, play_pics, play_heard[65], play_screen, play_auto, play_talks, play_at;   /* the screen that is up: 1 the name's, 2 the saved games', 3 the end, 4 it went back to the title; whether a page starts by itself; the boxes so far; the letter under the cursor */
#endif
extern bool menu_ok; void new_game(void) { memset(tally, 0, sizeof tally); ui_skin(sys->skin); memset(switches, 0, sizeof switches); memset(vars, 0, sizeof vars); memset(items, 0, sizeof items); gold = timer_left = 0; timer_on = false; may_save = true; extern void run_reset(void); run_reset(); scene.on = talking = pan_locked = false; pics_erase(); weather = 0; tone = (tone_t){100, 100, 100, 100, 100, 100, 100, 100, 0}; fade = fade_to = 0; box_place = 2; box_clear = box_fixed = false; { extern bool events_go_on; events_go_on = false; } face_sheet = -1; flash = 0; flash_time = shake_time = 0; menu_ok = true; n_party = 0; sys_music_reset(); boats_start(); party_start(); map = NULL; song_play(-1, 0, 100, 0); }
int main(void) {
    debug_init_isviewer(); display_init(RESOLUTION_320x240, DEPTH_16_BPP, 3, GAMMA_NONE, FILTERS_RESAMPLE); dfs_init(DFS_DEFAULT_LOCATION); joypad_init(); timer_init(); rdpq_init();
#ifdef CHECK
    rdpq_debug_start();
#endif
#ifdef HOG
    static void *volatile hog; hog = malloc(HOG);   /* a console with less memory still */
#endif
    int size; db = load("db.bin", 0, &size); rdpq_text_register_font(1, rdpq_font_load_builtin(FONT_BUILTIN_DEBUG_MONO)); extern void show_init(void); show_init(); sound_init(); ui_init(); party_start(); game_open(); width_load(); { extern int ram_base, ram_used(void), keep_bank_bytes; ram_base = ram_used() - (3 * SW * SH * 2 + 2 * SW * SH * 2 + 512 * 192) - keep_bank_bytes; }   /* what screen.c calls the screens */
    const uint32_t tick = TICKS_PER_SECOND / 60;
#ifdef PLAY
    extern volatile int play_from_start, play_ready, play_ask[4];
    while (play_ask[0] != 9) { joypad_poll(); wait_ms(1); }   /* until it is told how to start */
    play_ask[0] = 0;
#endif
start:
    new_game();
#if !defined TOUR && !defined MAP && !defined FIGHT && !defined ALIKE && !defined NOISES && !defined SONGS && !defined PLAY
    if (!menu_title()) 
#endif
        game_start();
#ifdef MAP
    party[0] = game->walker; n_party = 1;
#ifdef SCENE
    { extern int dbg_fast; dbg_fast = 1; extern bool dbg_calm; dbg_calm = true; static const uint16_t on_[] = {SCENE}; for (int i = 0; i < (int)(sizeof on_ / 2); i++) switches[on_[i]] = 1; }
#endif
    hero_look(); map_load(MAP, MAP_X, MAP_Y, DOWN); scene.on = false;
#endif
#ifdef PLAY
    /* Played from outside, by a test that writes in its memory. It starts at the beginning, or somewhere quiet to be sent from. */
    if (!play_from_start) { scene.on = false; n_party = 1; party[0] = game->walker; hero_look(); map_load(PLAY_MAP, PLAY_X, PLAY_Y, DOWN); scene.on = false; }
    play_ready = 1; while (play_ask[0] != 8) { joypad_poll(); wait_ms(1); } play_ask[0] = 0; must_refresh = true;   /* the switches are put in here, before anything runs */
#endif
#ifdef SKILLS
#ifndef SKILLS_WHO
#define SKILLS_WHO 1
#define SKILLS_WITH 2
#endif
    scene.on = false; n_party = 2; party[0] = SKILLS_WHO; party[1] = SKILLS_WITH; for (int i = 0; i < 2; i++) { man_level(&men[party[i]], 50); man_heal(&men[party[i]]); } hero_look(); battle(SKILLS, -1, true, false);
#endif
#ifdef DUEL
    scene.on = false; party[0] = 1; party[1] = 2; party[2] = 3; n_party = 3; for (int i = 1; i <= 3; i++) { man_level(&men[i], 9); man_heal(&men[i]); } for (int i = 1; i < 8; i++) items[i] = 3;
#ifdef DUEL_SKILL
    man_learn(&men[1], DUEL_SKILL, true);
#endif
#ifdef DUEL_SONG
    song_play(DUEL_SONG < 0 ? sys_music[1].n : DUEL_SONG, 100, 100, 0); wait_frames(120, screen_draw);
#endif
#ifdef DUEL_SAFE
    { extern bool dbg_safe, dbg_foes_hp; dbg_safe = dbg_foes_hp = true; }
#endif
    { int r_ = battle(DUEL, -1, true, false); debugf("RESULT %d, hp %d %d %d\n", r_, men[1].hp, men[2].hp, men[3].hp); extern void fight_back(void); fight_back(); }
#endif
#ifdef MOVIE
    { extern void movie_play(int n, int x, int y, int w, int h); movie_play(MOVIE, 0, 0, 320, 240); debugf("MOVIE OVER\n"); }
#endif
#ifdef STRESS
    /* The race of an RSP that goes to sleep as it is called: a bit of work and a wait, at every distance. */
    { extern uint32_t rspq_missed_wakes __attribute__((weak)); static uint16_t px[64 * 64] __attribute__((aligned(64))); surface_t to_ = surface_make_linear(px, FMT_RGBA16, 64, 64); uint32_t t0_ = get_ticks(); for (int i = 0; i < 400000; i++) { rdpq_attach(&to_, NULL); rdpq_set_mode_fill(RGBA32(i, 0, 0, 255)); rdpq_fill_rectangle(0, 0, 4, 4); for (volatile int d = i % 97; d > 0; d--) {} rdpq_detach(); for (volatile int d = i % 61; d > 0; d--) {} rspq_wait(); if (i % 50000 == 0 || i == 399999) debugf("STRESS %d, woken again %d\n", i, &rspq_missed_wakes ? (int)rspq_missed_wakes : -1); } debugf("STRESS OVER in %d ms\n", (int)(TICKS_TO_US(TICKS_DISTANCE(t0_, get_ticks())) / 1000)); while (1) {} }
#endif
#ifdef FIGHT
    party[0] = 1; n_party = 1; for (int i = FIGHT; i < FIGHT + 50; i++) { gold = 0; man_heal(&men[1]); debugf("FIGHT %d\n", i); int r_ = battle(i, -1, true, false); heap_stats_t h; sys_get_heap_stats(&h); debugf("RESULT %d heap %d of %d\n", r_, h.used, h.total); } debugf("ALL FOUGHT\n");
#endif
#ifdef ALIKE
    /* Every map from a new game that starts on it, by its door, and its screen after some frames: to be put beside the original's. */
    { uint32_t *doors = load("doors.bin", 0, &size); const uint16_t *d = (const uint16_t *)(doors + 1); static uint16_t shot[SW * SH] __attribute__((aligned(64))); surface_t to = surface_make_linear(shot, FMT_RGBA16, SW, SH);
      for (int k = ALIKE_FROM; k < (int)doors[0]; k += ALIKE) {
        new_game(); hero = (chara_t){0}; for (int i = 0; i < 4; i++) if (game->party[i]) party[n_party++] = game->party[i]; hero.pattern = 1; hero.speed = 4; hero.freq = 8; hero_look(); map_load(d[3 * k], d[3 * k + 1], d[3 * k + 2], DOWN); pressed = held = (joypad_buttons_t){0}; frames = 0;
        for (int i = 0; i < 150; i++) { map_update(); screen_update(); sound_update(); }
        data_cache_hit_writeback_invalidate(shot, sizeof shot); rdpq_attach(&to, NULL); screen_draw(); rdpq_detach_wait(); debugf("SHOT %d %d %d %d\n", d[3 * k], map->id, hero.x, hero.y); static char row[SW * 4 + 2]; static const char hx[] = "0123456789abcdef"; const uint16_t *q = UncachedAddr(shot);
        for (int y = 0; y < SH; y++) { for (int x = 0; x < SW; x++) { uint16_t v = q[y * SW + x]; for (int n = 0; n < 4; n++) row[4 * x + n] = hx[v >> (12 - 4 * n) & 15]; } for (int n = 0; n < 1280; n += 160) debugf("%.160s%s", row + n, n == 1120 ? "\n" : ""); }
      } debugf("ALL SHOT\n"); while (1) {} }
#endif
#ifdef SONGS
#ifndef SONG_FRAMES
#define SONG_FRAMES 720
#endif
    /* Every so many songs, some seconds each: what each costs. */
#ifndef SONGS_VOLUME
#define SONGS_VOLUME 100
#endif
#ifndef SONGS_BY
#define SONGS_BY 6
#endif
    { void nothing(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); } extern int stolen, most_voices; extern float sound_ms; char f[24]; for (int i = SONGS; i < 1000; i += SONGS_BY) { snprintf(f, sizeof f, "song%03d.bin", i); if (dfs_rom_size(f) <= 0) { snprintf(f, sizeof f, "song%03d.rec", i); if (dfs_rom_size(f) <= 0) break; }
        stolen = most_voices = 0; song_play(-1, 0, 100, 0); song_play(i, SONGS_VOLUME, 100, 0); for (int k = 0; k < SONG_FRAMES; k++) present(nothing); debugf("SONG %d: most voices %d, stolen %d, %.1f ms a frame, %.0f fps\n", i, most_voices, stolen, sound_ms, display_get_fps()); } debugf("ALL SUNG\n"); while (1) {} }
#endif
#ifdef NOISES
    /* Every noise at once and one after another, and songs under them: for listening to what comes out. */
    { extern int song_voices(void); void nothing(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); } for (int i = 0; i < 180; i++) { if (NOISES > 1 && i % 20 == 0) song_play(i / 20 * 9 % 80, 100, 100, 0); sound_play(i, 100, 100, 50); int size_; static uint32_t (*l)[2]; if (!l) l = load("sounds.bin", 0, &size_); int most = NOISES == 1 ? MIN(120, l[i][1] * 60 / 22050 + 10) : 14; for (int k = 0; k < most; k++) present(nothing); sound_stop(); } debugf("ALL HEARD\n"); while (1) {} }
#endif
    shown = get_ticks(); back_to_title = false;
    while (!back_to_title) {
        uint32_t now = get_ticks(); int steps = (TICKS_DISTANCE(shown, now) + (int)tick / 2) / (int)tick;
        extern int dbg_fast;
        if (steps < 1) steps = 1;
        if (steps > 4) { steps = 4; shown = now; } else shown += steps * tick;
        steps *= fast_now;
        uint32_t t0 = get_ticks();
        HEAP("start");
        for (int i = 0; i < steps && !back_to_title; i++) {
            if (!i) poll(); else { pressed = (joypad_buttons_t){0}; nav_up = nav_down = nav_left = nav_right = false; }
#ifdef PLAY
            { extern int pics_on(void); play_pics = pics_on(); }
            if (play_ask[0] == 3) { play_ask[0] = 0; scene.on = talking = false; n_party = 0; for (int i = 0; i < 4; i++) if (game->party[i]) party[n_party++] = game->party[i]; hero_look(); map_load(game->debug[0], game->debug[1], game->debug[2], DOWN); }
            if (play_ask[0] == 6) { save_write(play_ask[1]); play_ask[0] = 0; }
            if (play_ask[0] == 5) { save_read(play_ask[1]); play_ask[0] = 0; }
            if (play_ask[0] == 7) { new_game(); hero = (chara_t){0}; hero.pattern = 1; hero.speed = 4; hero.freq = 8; hero_look(); map_load(PLAY_MAP, PLAY_X, PLAY_Y, DOWN); scene.on = false; play_ask[0] = 0; }   /* as good as another console */
            if (play_ask[0] == 1) { play_ask[0] = 0; scene.on = false; tone = (tone_t){100, 100, 100, 100, 100, 100, 100, 100, 0}; fade = fade_to = 0; hero.hidden = hero.through = hero.forced = pan_locked = false; hero_look(); map_load(play_ask[1], play_ask[2], play_ask[3], DOWN); }
            if (play_ask[0] == 10) { play_ask[0] = 0; play_ask[3] = -1; play_ask[3] = battle(play_ask[1], -1, true, false); }
            if (play_ask[0] == 2) { play_ask[0] = 0; hero_look(); must_refresh = true; }
#endif
#ifdef RELEASE
            if (pressed.start) { extern void menu_start(void); menu_start(); shown = get_ticks(); break; }   /* over a message too: a game may be all messages for a long while */
#else
            if (pressed.start && talking) se(SE_NO); else if (pressed.start) { extern void menu_debug(void); menu_debug(); shown = get_ticks(); break; }
#endif
#ifdef TOUR
            static int stops, since; if (!i && (since += steps) >= TOUR) { since = 0; if (++stops > TOUR_STOPS) { debugf("TOUR OVER\n"); while (1) {} } if (stops >= 49) debugf("HOP from %d\n", map->id); hop(1); HEAP("a hop"); heap_stats_t h; sys_get_heap_stats(&h); debugf("stop %d map %d heap %d of %d\n", stops, map->id, h.used, h.total); }
#endif
#ifdef LOG
            HEAP("hop"); uint32_t a_ = get_ticks(); map_update(); uint32_t b_ = get_ticks(); HEAP("map_update"); screen_update(); HEAP("screen_update"); uint32_t c_ = get_ticks(); spent[0] += TICKS_DISTANCE(a_, b_); spent[1] += TICKS_DISTANCE(b_, c_); n_spent++;
#else
            map_update(); screen_update();
#endif
        }
        uint32_t w0 = get_ticks(); surface_t *to = display_get(); t0 += TICKS_DISTANCE(w0, get_ticks()); /* the wait for the television is not work */
        rdpq_attach(to, NULL);
#ifdef LOG
        uint32_t d_ = get_ticks(); screen_draw(); spent[2] += TICKS_DISTANCE(d_, get_ticks()); HEAP("screen_draw");
#else
        screen_draw();
#endif
        fast_say();
        cpu = cpu * .9f + .1f * TICKS_TO_US(TICKS_DISTANCE(t0, get_ticks())) / 1000.f; rdpq_detach_show(); sound_update(); HEAP("sound");
        if (numbers) { rspq_wait(); all = all * .9f + .1f * TICKS_TO_US(TICKS_DISTANCE(t0, get_ticks())) / 1000.f; }
#ifdef LOG
        static int was; if (frames / 60 != was) { was = frames / 60; heap_stats_t h; sys_get_heap_stats(&h); extern float sound_ms; extern int song_voices(void); debugf("t %d map %d at %d,%d fps %.1f cpu %.1f heap %d scene %d talk %d sound %.1f voices %d | logic %lu update %lu draw %lu us\n", was, map->id, hero.x, hero.y, display_get_fps(), cpu, h.used, scene.on, talking, sound_ms, song_voices(), TICKS_TO_US(spent[0]) / MAX(1, n_spent), TICKS_TO_US(spent[1]) / MAX(1, n_spent), TICKS_TO_US(spent[2]) / MAX(1, n_spent)); memset(spent, 0, sizeof spent); n_spent = 0; }
#endif
    }
    
#ifdef PLAY
    play_screen = 4;
#endif
    goto start;
}
