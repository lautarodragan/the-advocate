/* An RPG Maker 2000 game on the Nintendo 64: what pack.py writes, and what
 * the engine keeps of it while it runs. */
#pragma once
#include <libdragon.h>
#include <string.h>
#undef MIN
#undef MAX
#define MIN(a, b) ((a) < (b) ? (a) : (b))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define SW 320
#define SH 240
#define STEP 256                                     /* a cell, in RM2k's steps */

/* --- the files, read in place --- */
typedef struct { uint16_t w, h, stride, a; uint32_t b, c; uint8_t pal[768]; uint8_t pix[]; } image_t;
typedef struct { uint16_t code; uint8_t indent, n; uint32_t params, text; } cmd_t;
typedef struct { uint16_t flags, switch_a, switch_b, var; int32_t value; uint16_t item, actor, timer; uint8_t compare, look;
    int16_t sheet; uint16_t index; uint8_t dir, pattern, layer, trigger, anim, move, speed, freq;
    uint8_t translucent, no_overlap, repeat, skippable; uint32_t cmds, route; uint16_t n_cmds, n_route, tile, timer2; } page_t;
typedef struct { uint16_t id, x, y, n_pages; uint32_t pages, name; } event_t;
typedef struct { char magic[4]; uint16_t id, w, h, chipset; uint32_t cells, events; uint16_t n_events; int16_t pano;
    uint8_t loop_x, loop_y, auto_x, auto_y; int8_t sx, sy; uint8_t scroll, music; int16_t song; uint8_t volume, tempo, pad[28]; } map_t;
typedef struct { uint32_t cmds; uint16_t n; uint8_t trigger, asks; uint16_t sw, pad; } common_t;
typedef struct { int16_t sheet; uint8_t index, transparent; uint16_t level, pad; uint32_t name; } actor_t;
typedef struct { char magic[4]; uint16_t map, x, y, n_common; uint32_t common, actors; uint16_t n_actors, newer, party[4], debug[3], walker; uint32_t data; } game_t;   /* `newer`: RPG Maker 2000 from its version 1.50, or 2003 from its 1.05, which draw a battle animation over the pictures; `debug`: the map and the cell a [Debug] game starts on, 0 for none; `walker`: who is put to walk where nobody would be seen; `data`: a number of its data, which a saved game keeps */
/* A saved game is written and read by the same functions, each for what it
 * has: `IO` puts a thing in, or takes it out. save.c. */
extern bool io_writing; void io(void *p, int n);
#define IO(x) io(&(x), sizeof(x))
typedef struct { int16_t sheet; uint8_t cyclic, fast, lower[162], upper[144]; uint16_t terrain[162]; } __attribute__((packed)) chipset_t;
typedef struct { uint16_t id, draw[4]; } __attribute__((packed)) kind_t;
#define AT(base, off) ((const void *)((const uint8_t *)(base) + (off)))

/* --- a character: the hero or an event --- */
enum { UP, RIGHT, DOWN, LEFT };
enum { BELOW, SAME, ABOVE };
typedef struct {
    int id;                                          /* 0 is the hero */
    const event_t *ev; const page_t *page;
    int x, y, from_x, from_y, left, dir, face, layer, sheet, index, tile, pattern, count, stop, max_stop, speed, freq, transparency;
    bool through, locked, still, erased, jumping, no_overlap, hidden, starting, by_key, busy, passes;   /* the last: a route let it through everything, which outlives its page */
   
    int anim; double flash; int flash_time, flash_rgb[3];
    const uint32_t *route; int n_route, at; bool repeat, skippable, forced; /* a MoveEvent's */
    int own_at, page_freq, page_dir;                 /* the page's own route; what to go back to */
} chara_t;

/* --- somebody's commands, running --- */
typedef struct { const void *base; const cmd_t *cmds; int n, at, event; } frame_t;
typedef struct interp {
    frame_t stack[24]; int depth, wait; bool on, wait_routes, by_key, key_wait; int key_var; const int32_t *key_p; int key_n;
    uint8_t branch[64]; bool shows;                  /* the box that is open is this one's */
} interp_t;

extern const game_t *game; extern const map_t *map; extern const chipset_t *chipset;
extern int flashes; extern chara_t hero, *events; extern int n_events, frames;
/* A map may go on from its other side: its places are counted round. */
#define LOOP_X (map->scroll & 2)
#define LOOP_Y (map->scroll & 1)
static inline int round_to(int v, int n) { v %= n; return v < 0 ? v + n : v; }
static inline int round_x(int x) { return LOOP_X ? round_to(x, map->w) : x; }
static inline int round_y(int y) { return LOOP_Y ? round_to(y, map->h) : y; }
int on_x(const chara_t *c), on_y(const chara_t *c);  /* where on the screen a character's tile is, by the camera */
extern int cam_x, cam_y, far_x, far_y;               /* the screen's corner on the map; and with every time it went round */
void chipset_change(int id); int chipset_now(void); const chipset_t *chipset_row(int id); int event_tile(const page_t *p);
enum { SAVES, FIGHTS, WINS, LOSSES, RUNS }; extern int tally[5];   /* what a variable may ask for */
static inline int in_(int i, int n) { return i < 0 || i >= n ? 0 : i; }   /* what a variable names may not be there */
extern uint8_t switches[5001]; extern int32_t vars[5001]; extern uint16_t items[1000]; extern int gold, party[4], n_party, timer_left; extern bool timer_on;
typedef struct { int left; bool on, shown, fights; } clock2_t; extern clock2_t clock2;   /* RPG Maker 2003 has a second timer */
extern bool must_refresh;
extern interp_t scene;                               /* the one in the foreground */

/* game.c */
void game_start(void); void map_load(int id, int x, int y, int dir); void map_update(void); void pages_refresh(void); void changed_switches(int a, int b); void changed_vars(int a, int b);
const common_t *common_event(int id); void hero_look(void);
/* walk.c */
chara_t *who(int target, int self); bool walk(chara_t *c, int dir); void chara_update(chara_t *c); void hero_update(void); void route_force(chara_t *c, const cmd_t *cmd, const int32_t *p);
bool routes_over(void); void routes_halt(void); int terrain_at(int x, int y); extern const int DX[8], DY[8];
extern chara_t boat[2]; extern int boat_map[2], aboard; bool boat_on_off(void); void boats_start(void); void boats_io(void);
/* run.c */
void run_start(interp_t *in, const void *base, const cmd_t *cmds, int n, int event, bool by_key); void run(interp_t *in);
/* screen.c */
typedef struct { double r, g, b, s, to_r, to_g, to_b, to_s; int time; } tone_t;
extern tone_t tone; extern double flash; extern int flash_rgb[3], flash_time; extern int pan_x, pan_y, pan_to_x, pan_to_y, pan_speed; extern bool pan_locked; extern int fade, fade_to; extern int shake_power, shake_speed, shake_time, shake_x;
void screen_init(void); void screen_map(void); void screen_update(void); void screen_draw(void); extern bool numbers;
/* talk.c */
extern bool talking; void talk_start(const char *const *lines, int n, int choices, int cancel); void talk_number(const char *const *lines, int n, int digits, int var); void talk_update(void); void talk_draw(void); extern int chosen;
/* main.c */
extern joypad_buttons_t pressed, held; extern joypad_inputs_t pad;
void *load(const char *fmt, int n, int *size); void missing(const char *what, int n);
/* ui.c: windows and letters, painted by the CPU on a sheet the size of the
 * screen, only when they change, and laid over the rest every frame. */
void ui_init(void); void ui_skin(int n); int ui_skin_now(void); void ui_begin(void); void ui_end(void); void ui_clear(void); void ui_window(int x, int y, int w, int h); void ui_cursor(int x, int y, int w, int h, int phase);
int ui_letter(int x, int y, int color, int c); int ui_text(int x, int y, int color, const char *s); void ui_right(int x, int y, int color, const char *s); void ui_num(int x, int y, int color, int n); void ui_face(int sheet, int index, int x, int y, bool turned); void ui_arrow(int x, int y, int up);
void ui_draw(void); int ui_width(const char *s); extern int ui_top, ui_bottom;
/* show.c: pictures, weather, and RM2k's battle animations over the map */
void pic_show(const int32_t *p, int n); void pic_move(const int32_t *p, int n); void pic_erase(int id); void pics_erase(void); void show_update(void); void show_pics(int cx, int cy); void show_weather(void);
typedef struct { int16_t x, y, cell; uint16_t zoom; uint8_t tr, r, g, b, s, pad; } cell_t; typedef struct { uint32_t cells, n; } aframe_t;
typedef struct { uint16_t frame; int16_t sound; uint8_t volume, scope, r, g, b, power, shake, pad; } timing_t;
typedef struct { int16_t sheet; uint8_t screen, place; uint16_t n_frames, n_timings; uint32_t frames, timings; } anim_t;
int anim_start(int id, chara_t *on, bool everywhere); void anim_draw(int cx, int cy); void anim_draw_at(int id, int frame, int x, int y); const anim_t *anim_get(int id); void anim_timing(int id, int frame); bool anim_running(void); const image_t *anim_sheet(int n);
extern int weather, weather_power;
uint16_t *tint_pal(const image_t *img, int r, int g, int b, int s, bool keyed); /* a palette for this frame */
int chara_x(const chara_t *c); int chara_y(const chara_t *c);
/* sound.c */
typedef struct { int16_t n; uint8_t volume, tempo; } noise_t; typedef struct { int16_t skin; uint8_t stretch, pad; noise_t se[12], music[8]; uint8_t fades[6]; } system_t; void noise_play(int n); extern const system_t *sys; extern noise_t sys_music[8]; void sys_music_reset(void);   /* the System's songs, which an event may change */
enum { SE_CURSOR, SE_OK, SE_BACK, SE_NO, SE_BATTLE, SE_ESCAPE, SE_ENEMY_HITS, SE_ENEMY_HURT, SE_HURT, SE_DODGE, SE_ENEMY_DIES, SE_ITEM };
void sound_init(void); void sound_play(int n, int volume, int tempo, int balance); void se(int k); void sound_update(void); void sound_stop(void);
void song_play(int n, int volume, int tempo, int fadein); void song_side(int balance); void song_fade(int ms); void song_keep(void); void song_kept(void); void song_aside(void); void song_back(void); void song_io(void); void song_update(void);
extern int face_sheet, face_index, box_place, cam_x, cam_y; extern bool face_right, face_turned, box_clear, box_fixed, pad_up, pad_down, pad_left, pad_right; void arrow_draw(int x, int y); const char *actor_name(int id);

#if defined HEAPS
void heap_look(const char *where);
#define HEAP(w) heap_look(w)
#else
#define HEAP(w) ((void)0)
#endif
