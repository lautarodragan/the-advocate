/* An event's commands, with RM2k's own numbers and parameters. What is not
 * here yet is said once in the log and passed over. */
#include "db.h"
bool timer_shown, timer_fights; extern bool back_to_title, may_save, menu_ok, fighting; extern interp_t fight_run; bool battle_command(interp_t *in, int code, const int32_t *p, int n); bool battle_asks(const int32_t *p, int n);
#define V(i) (vars[(i) < 0 || (i) > 5000 ? 0 : (i)])
static int mem_map;
void run_start(interp_t *in, const void *base, const cmd_t *cmds, int n, int event, bool by_key) {
    memset(in, 0, sizeof *in); in->on = n > 0; in->by_key = by_key; in->stack[0] = (frame_t){base, cmds, n, 0, event};
}
/* On from the command at hand to the next of its own indent that is `a`, `b` or `c`. */
static void skip_to(frame_t *f, int indent, int a, int b, int c) {
    for (; f->at < f->n; f->at++) { const cmd_t *k = &f->cmds[f->at]; if (k->indent == indent && (k->code == a || k->code == b || k->code == c)) return; }
}
static bool cmp(int a, int b, int how) { switch (how) { case 0: return a == b; case 1: return a >= b; case 2: return a <= b; case 3: return a > b; case 4: return a < b; default: return a != b; } }
static bool in_party(int id) { for (int i = 0; i < n_party; i++) if (party[i] == id) return true; return false; }
static void set_var(int id, int op, int v) {
    int64_t x = V(id);
    switch (op) { case 0: x = v; break; case 1: x += v; break; case 2: x -= v; break; case 3: x *= v; break; case 4: if (v) x /= v; break; case 5: x = v ? x % v : 0; break; }
    V(id) = MAX(-999999, MIN(999999, x));
}
/* Out of a map and into the next, dark in between; everybody waits. A screen
 * a command left dark stays so, and a transition may be none. */
int transition[6]; static bool dark; int talked_at;          /* the last frame with a message on the screen, 0 for none yet */
extern void (*shown_by)(void); static void fade_all(int to, int frames_) { fade_to = to; int from = fade; for (int i = 1; i <= frames_; i++) { present(shown_by); screen_update(); fade = from + (to - from) * i / frames_; } fade = fade_to = to; }
extern bool shift(int which, bool comes_in);
static void go_dark(int t) { if (t >= 19) fade = fade_to = 255; else if (!shift(t, false)) fade_all(255, 35); }
static void go_light(int t) { if (t >= 19) fade = fade_to = 0; else if (!shift(t, true)) fade_all(0, 35); }
/* A fight, between two maps' worth of black: two flashes and the map goes, the
 * fight comes, the fight goes, and the map comes back. One that starts with the
 * screen already dark only waits, and leaves it dark. */
static void black(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); }
void fight_leaves_map(void) {
    if (dark) { for (int i = 0; i < 40; i++) present(black); return; }
    for (int k = 0; k < 2; k++) { flash_rgb[0] = flash_rgb[1] = flash_rgb[2] = 31; flash = 31; flash_time = 10; for (int i = 0; i < 10; i++) { present(screen_draw); flash -= flash / flash_time; flash_time--; } flash = 0; flash_time = 0; }
    go_dark(transition[2]); if (transition[2] == 20) for (int i = 0; i < 40; i++) present(black);
}
void fight_shows(void (*draw)(void), bool comes) { shown_by = draw; if (comes) { fade = fade_to = 255; go_light(transition[3]); } else { go_dark(transition[4]); fade = fade_to = 255; } shown_by = screen_draw; }
void fight_back(void) { fade = fade_to = 255; if (!dark) go_light(transition[5]); }
/* One from a page or a common event that runs beside waits for the end of the
 * tick, and what follows it goes on until its next wait: so RM2k's. */
static struct { bool on; int m, x, y, dir; } put_off;
static void teleport(int m, int x, int y, int dir) {
    if (!dark) go_dark(transition[0]); fade = fade_to = 255; extern void map_before(void);
    for (int again = 0;; again++) { put_off.on = false; bool other = map->id != m; map_load(m, x, y, dir); if (other) map_before(); if (!put_off.on || again > 8) break; m = put_off.m; x = put_off.x; y = put_off.y; dir = put_off.dir; }
    if (!dark) go_light(transition[1]); pressed = (joypad_buttons_t){0};
}
static bool teleport_from(interp_t *in, int m, int x, int y, int dir) { if (in == &scene || in == &fight_run) { teleport(m, x, y, dir); return true; } put_off = (typeof(put_off)){true, m, x, y, dir}; return false; }
void teleport_put_off(void) { if (put_off.on) teleport(put_off.m, put_off.x, put_off.y, put_off.dir); }

/* A pan is waited for until the screen stops: one told before it, that nobody
 * waited for and still goes, counts too. */
static int pan_wait(void) { int far = MAX(abs(pan_to_x - pan_x), abs(pan_to_y - pan_y)); return (far + pan_speed - 1) / pan_speed; }

/* Messages: a ShowMessage and the lines and the choice that follow it. */
static const char *text_of(frame_t *f, const cmd_t *c) { return c->text ? AT(f->base, c->text) : ""; }
static void message(interp_t *in, frame_t *f, const cmd_t *c) {
    const char *lines[4]; int n = 0, choices = 0, cancel = 0; lines[n++] = text_of(f, c);
    while (f->at < f->n && f->cmds[f->at].code == 20110 && n < 4) lines[n++] = text_of(f, &f->cmds[f->at++]);
    if (n <= 3 && f->at < f->n && f->cmds[f->at].code == 10150) { const int32_t *q = AT(f->base, f->cmds[f->at++].params); talk_number(lines, n, q[0], q[1]); return; }   /* in the same box */
    if (f->at < f->n && f->cmds[f->at].code == 10140) {
        const cmd_t *q = &f->cmds[f->at]; int all = 0;
        for (int i = f->at + 1; i < f->n && !(f->cmds[i].code == 20141 && f->cmds[i].indent == q->indent); i++) if (f->cmds[i].code == 20140 && f->cmds[i].indent == q->indent && ((const int32_t *)AT(f->base, f->cmds[i].params))[0] < 4) all++;   /* the fifth is what a cancel does: it is not written */
        if (n + MIN(all, 4) <= 4) { f->at++; goto choice; }
        talk_start(lines, n, 0, 0); return;
choice: for (int i = f->at; i < f->n && !(f->cmds[i].code == 20141 && f->cmds[i].indent == q->indent); i++)
            if (f->cmds[i].code == 20140 && f->cmds[i].indent == q->indent && choices < 4 && ((const int32_t *)AT(f->base, f->cmds[i].params))[0] < 4) { lines[n++] = text_of(f, &f->cmds[i]); choices++; }
        cancel = ((const int32_t *)AT(f->base, q->params))[0];
    }
    talk_start(lines, n, choices, cancel);
}

/* What a level given by an event brings, told as after a fight: a box for each
 * who went up, or more if they learn much. No face is by it. */
static char told[32][64]; static int8_t told_page[32]; static int told_n, told_at, told_face;
static void tell_level(man_t *m, const uint8_t *knew) {
    int page = told_n ? told_page[told_n - 1] + 1 : 0, k = 0;
#define LINE(...) do { if (told_n < 32) { snprintf(told[told_n], sizeof *told, __VA_ARGS__); told_page[told_n++] = page + k++ / 4; } } while (0)
    LINE("%s %s %d%s", m->name, word(T_LEVEL), m->level, word(T_LEVEL_UP));
    for (int s = 1; s < 416; s++) if (man_knows(m, s) && !(knew[s >> 3] >> (s & 7) & 1)) LINE("%s%s", STR(SKILL(s)->name), word(T_SKILL_LEARNED));
}
static void tell(void) {
    extern int face_sheet; if (!told_at) { told_face = face_sheet; face_sheet = -1; }
    const char *l[4]; int n = 0, page = told_page[told_at]; for (; told_at < told_n && told_page[told_at] == page && n < 4; told_at++) l[n++] = told[told_at];
    talk_start(l, n, 0, 0);
}

/* Who a command is for: everybody, one by number, or one by a variable. */
#define MEN(...) do { int who_ = P(0) == 1 ? P(1) : P(0) == 2 ? V(P(1)) : 0; for (int i_ = 0; i_ < (P(0) ? 1 : n_party); i_++) { man_t *m = &men[(P(0) ? who_ : party[i_]) & 63]; __VA_ARGS__ } must_refresh = true; } while (0)
#define OPER(i) (P(i) ? V(P((i) + 1)) : P((i) + 1))
/* An inn: free, it asks nothing. The night is a fade out, the inn's song once
 * or ten seconds of it if it has one, and a fade in, whatever was dark. */
bool menu_inn(int kind, int price) {
    extern bool talk_gold, song_once(void); extern int talk_poor;
    if (price) {
        char a[80]; int k = kind ? T_INN_B_GREETING_1 : T_INN_A_GREETING_1; snprintf(a, sizeof a, "%s %d%s %s", word(k), price, word(T_GOLD), word(k + 1)); const char *l[4] = {a, word(k + 2), word(k + 3), word(k + 4)};
        talk_gold = true; talk_poor = gold < price; talk_start(l, 4, 2, 2); while (talking) { present(screen_draw); screen_update(); talk_update(); } talk_gold = false; talk_poor = 0;
        bool yes = chosen == 0; chosen = -1; pressed = (joypad_buttons_t){0}; if (!yes) return false; gold -= price;
    }
    fade_all(255, 35);
    if (sys_music[3].n >= 0) { song_aside(); song_play(sys_music[3].n, sys_music[3].volume, sys_music[3].tempo, 0); for (int i = 0; i < 600 && !song_once(); i++) present(screen_draw); song_back(); }
    for (int i = 0; i < n_party; i++) man_heal(&men[party[i]]); must_refresh = true; dark = false; fade_all(0, 35); return true;
}
void run_io(void) { IO(transition); IO(dark); IO(timer_shown); IO(timer_fights); IO(mem_map); if (!io_writing) fade = fade_to = dark ? 255 : 0; }
void run_reset(void) { put_off.on = false; for (int i = 0; i < 6; i++) transition[i] = sys->fades[i]; dark = false; clock2 = (clock2_t){0}; timer_shown = timer_fights = false; }
void run(interp_t *in) {
    if (!in->on) return;
    for (int done = 0; done < 5000; done++) {
        if (in->wait > 0) { in->wait--; return; }
        if (in->wait_routes) { if (!routes_over()) return; in->wait_routes = false; }
        if (talking && (in == &scene || in == &fight_run || in->shows)) return;   /* one that runs beside waits for its own box, and for nobody else's */
        in->shows = false;
        if (in->key_wait) {
            /* Not with a message open, nor while RM2k would still be closing it:
             * the A that ends a message is the message's. */
            if (in->key_p[1] && (talking || (talked_at && frames - talked_at < 8))) { V(in->key_var) = 0; return; }
            /* While it waits a press counts, and when it does not, what is held.
             * The later editors ask for Shift and each direction by itself, down
             * first: 2000's right after B, and 2003's past its number keys and
             * the variable for how long it took. The highest number wins. */
            const int32_t *p = in->key_p; int k = 0, n_ = in->key_n; joypad_buttons_t j = !p[1] ? held : pressed;
#define ASK(i) ((i) < n_ && p[i])
            int one = game->newer == 2 ? (n_ > 10 ? 9 : n_ == 10 ? 5 : 0) : n_ > 5 ? 5 : 0; bool down = one ? ASK(one + 1) : ASK(2), left = one ? ASK(one + 2) : ASK(2), right = one ? ASK(one + 3) : ASK(2), up = one ? ASK(one + 4) : ASK(2), lean = !p[1];
            if (down && (j.d_down || (lean && pad.stick_y < -40))) k = 1; if (left && (j.d_left || (lean && pad.stick_x < -40))) k = 2; if (right && (j.d_right || (lean && pad.stick_x > 40))) k = 3; if (up && (j.d_up || (lean && pad.stick_y > 40))) k = 4;
            if (ASK(3) && j.a) k = 5; if (ASK(4) && j.b) k = 6; if (one && ASK(one) && j.c_right) k = 7;
            V(in->key_var) = k; changed_vars(in->key_var, in->key_var); if (!k && p[1]) return; in->key_wait = false;   /* a press is everybody's who waits for one, and the hero's too, as in RM2k: a page beside that opens a menu with B does not keep it from the menu */
        }
        /* What the last command changed is looked at now: a parallel page that
         * puts another in its own place, or erases itself, stops here; not one
         * that only takes itself away. */
        if (must_refresh && !fighting) { pages_refresh(); if (!in->on) return; }
        if (told_at < told_n) { if (!talking) tell(); return; } if (told_n && !talking) { told_n = told_at = 0; extern int face_sheet; face_sheet = told_face; }
        frame_t *f = &in->stack[in->depth];
        if (f->at >= f->n) { if (!in->depth) { in->on = false; return; } in->depth--; continue; }
        const cmd_t *c = &f->cmds[f->at++]; const int32_t *p = AT(f->base, c->params); int ind = c->indent;
#define P(i) ((i) < c->n ? p[i] : 0)
        /* One box at a time: whoever runs beside waits for the one that is open,
         * and so does what takes the screen away. */
        if (talking) switch (c->code) { case 10110: case 10140: case 10150: case 10710: case 10720: case 10730: case 10740: case 10810: case 10830: case 11910: case 11950: case 12420: f->at--; return; }
#if defined TOUR || defined ALIKE
        if (c->code == 10740 || c->code == 11910 || c->code == 11950 || c->code == 10720 || c->code == 12420) continue;   /* nobody is there to answer */
#endif
        switch (c->code) {
        case 10150: { const char *none[1]; talk_number(none, 0, P(0), P(1)); in->shows = true; return; }
        case 0: case 10: case 12410: case 22410: case 12110: case 20110: case 22011: case 20141: break;
        case 10120: box_clear = P(0); box_place = P(1); box_fixed = !P(2); { extern bool events_go_on; events_go_on = P(3); } break;
        case 10130: face_sheet = P(c->n - 1); face_index = P(0); face_right = P(1); face_turned = P(2) && c->n > 3; break;   /* the last of all is the sheet */
        case 10680: ui_skin(P(c->n - 1)); break;
        case 10110: message(in, f, c); in->shows = true; return;
        case 10140: { f->at--; const cmd_t *q = c; const char *lines[4]; int n = 0; f->at++;   /* a choice with no message before */
            for (int i = f->at; i < f->n && !(f->cmds[i].code == 20141 && f->cmds[i].indent == ind); i++) if (f->cmds[i].code == 20140 && f->cmds[i].indent == ind && n < 4 && ((const int32_t *)AT(f->base, f->cmds[i].params))[0] < 4) lines[n++] = text_of(f, &f->cmds[i]);
            talk_start(lines, n, n, ((const int32_t *)AT(f->base, q->params))[0]); in->shows = true; return; }
        case 20140:                                  /* an option: the one picked goes in, the rest are passed */
            if (chosen < 0 || P(0) != chosen) { skip_to(f, ind, 20140, 20141, 20141); if (chosen >= 0 && f->at < f->n) break; if (f->at < f->n) f->at = f->at; }
            else chosen = -1;
            break;
        case 10210: { int a = P(1), b = P(0) == 1 ? P(2) : P(1); if (P(0) == 2) a = b = V(P(1));
            for (int i = MAX(a, 1); i <= MIN(b, 5000); i++) switches[i] = P(3) == 0 ? 1 : P(3) == 1 ? 0 : !switches[i];
            changed_switches(a, b); break; }
        case 10220: { int v = 0;
            switch (P(4)) {
            case 0: v = P(5); break; case 1: v = V(P(5)); break; case 2: v = V(V(P(5))); break;
            case 3: { int lo = MIN(P(5), P(6)), hi = MAX(P(5), P(6)); v = lo + rand() % (hi - lo + 1); break; }
            case 4: v = P(6) ? worn_count(P(5)) : items[in_(P(5), 1000)]; break;
            case 5: { man_t *m = &men[P(5) & 63]; int k = P(6); v = k == 0 ? m->level : k == 1 ? m->exp : k == 2 ? m->hp : k == 3 ? m->sp : k < 10 ? man_stat(m, k - 4) : k < 15 ? m->equip[k - 10] : 0; break; }
            case 6: { chara_t *o = who(P(5), f->event); if (o) switch (P(6)) { case 0: v = map->id; break; case 1: v = o->x; break; case 2: v = o->y; break; case 3: v = o->face == UP ? 8 : o->face == RIGHT ? 6 : o->face == DOWN ? 2 : 4; break;
                case 4: { extern void camera(void); camera(); v = on_x(o) + 8; break; } case 5: { extern void camera(void); camera(); v = on_y(o) + 16; break; } } break; }
            case 7: switch (P(5)) { case 0: v = gold; break; case 1: v = timer_left / 60; break; case 2: v = n_party; break; case 3: case 4: case 5: case 6: case 7: v = tally[P(5) - 3]; break; case 9: v = clock2.left / 60; break; default: missing("a count", P(5)); } break;
            default: missing("a variable's source", P(4)); }
            int a = P(1), b = P(0) == 1 ? P(2) : P(1); if (P(0) == 2) a = b = V(P(1));
            for (int i = MAX(a, 1); i <= MIN(b, 5000); i++) set_var(i, P(3), v);
            changed_vars(a, b); break; }
        case 10230: { int s = P(1) ? V(P(2)) : P(2); if (P(5)) { if (P(0) == 0) clock2.left = s * 60 + 59; else { clock2.on = P(0) == 1; clock2.shown = clock2.on && P(3); clock2.fights = clock2.on && P(4); } } else if (P(0) == 0) timer_left = s * 60 + 59; else { timer_on = P(0) == 1; timer_shown = timer_on && P(3); timer_fights = timer_on && P(4); } must_refresh = true; break; }
        case 10310: { int v = P(1) ? V(P(2)) : P(2); gold = MAX(0, MIN(999999, gold + (P(0) ? -v : v))); break; }
        case 10320: { int id = (P(1) ? V(P(2)) : P(2)) % 1000, v = P(3) ? V(P(4)) : P(4); items[id] = MAX(0, MIN(99, items[id] + (P(0) ? -v : v))); must_refresh = true; break; }
        case 10330: { int id = P(1) ? V(P(2)) : P(2);
            if (!P(0)) { if (!in_party(id) && n_party < 4) party[n_party++] = id; }
            else for (int i = 0; i < n_party; i++) if (party[i] == id) { memmove(&party[i], &party[i + 1], (3 - i) * sizeof *party); n_party--; break; }
            hero_look(); must_refresh = true; break; }
        case 10410: case 10420: { bool more = c->code == 10410; if (P(5) && talking) { f->at--; return; } if (P(5)) told_n = told_at = 0;
            MEN({ int was = m->level, by = P(2) ? -OPER(3) : OPER(3); uint8_t knew[52]; memcpy(knew, m->skills, 52); if (more) man_gain(m, by); else man_level(m, m->level + by); if (P(5) && m->level > was) tell_level(m, knew); }); break; }
        case 10430: MEN({ int v = OPER(4); m->mod[P(3) % 6] += P(2) ? -v : v; }); break;
        case 10440: MEN({ man_learn(m, OPER(3), !P(2)); }); break;
        case 10450: MEN({ if (!P(2)) { int id = P(3) ? V(P(4)) : P(4); int t = ITEM(id)->type; if (t >= IT_WEAPON && t <= IT_OTHER) { if (!items[id]) item_add(id, 1); man_wear(m, t - 1, id); } } else for (int k = 0; k < 5; k++) if (P(3) == 5 || P(3) == k) man_wear(m, k, 0); }); break;
        case 10460: MEN({ int v = OPER(3); if (P(2)) man_hp(m, -v, P(5)); else man_hp(m, v, false); }); break;
        case 10470: MEN({ int v = OPER(3); man_sp(m, P(2) ? -v : v); }); break;
        case 10480: MEN({ man_state(m, P(3), !P(2)); }); break;
        case 10490: MEN({ man_heal(m); }); break;
        case 10500: MEN({ int d = MAX(0, P(2) - man_stat(m, DEF) * P(3) / 400 - man_stat(m, SPI) * P(4) / 800); if (P(5)) { int a = MAX(1, d * P(5) * 5 / 100); d += rand() % (2 * a + 1) - a; } d = MAX(0, d); man_hp(m, -d, true); if (P(6)) V(P(7)) = d; }); break;
        case 10610: snprintf(men[P(0) & 63].name, 14, "%s", text_of(f, c)); break;
        case 10620: snprintf(men[P(0) & 63].title, 14, "%s", text_of(f, c)); break;
        case 10630: { man_t *m = &men[P(0) & 63]; m->sheet = P(4); m->sheet_index = P(1); m->faint = P(2); hero_look(); break; }
        case 10640: { man_t *m = &men[P(0) & 63]; m->face = P(c->n - 1); m->face_index = P(1); break; }
        case 10710: { int t = P(0) ? V(P(1)) : P(1), r = battle(t, P(2) == 1 ? P(c->n - 1) : -1, P(3), P(5)); bool other = back_to_title; if (other) return;
            if (r == LOST && !P(4)) { menu_over(); return; } fight_back();
            if (r == FLED && P(3) == 1) { in->on = false; return; }
            if (P(3) == 2 || P(4) == 1) { skip_to(f, ind, r == WON ? 20710 : r == FLED ? 20711 : 20712, 20713, 20713); if (f->at < f->n) f->at++; } break; }
        case 20710: case 20711: case 20712: skip_to(f, ind, 20713, 20713, 20713); break;
        case 20713: break;
        case 10720: { bool did; menu_shop(P(1), P(0), p + 4, c->n - 4, &did); if (P(2)) { skip_to(f, ind, did ? 20720 : 20721, 20722, 20722); if (f->at < f->n) f->at++; } break; }
        case 20720: case 20721: case 20722: skip_to(f, ind, 20722, 20722, 20722); if (f->at < f->n) f->at++; break;
        case 10730: { bool stay = menu_inn(P(0), P(1)); if (P(2)) { skip_to(f, ind, stay ? 20730 : 20731, 20732, 20732); if (f->at < f->n) f->at++; } break; }
        case 20730: case 20731: case 20732: skip_to(f, ind, 20732, 20732, 20732); if (f->at < f->n) f->at++; break;
        case 10740: menu_name(P(0), P(2)); break;
        case 11910: menu_save(); break;
        case 11930: may_save = P(0); break;
        case 11950: menu_main(); if (!in->on) return; break;   /* its Debug may have gone to another map */
        case 11960: menu_ok = P(0); break;
        case 12420: menu_over(); if (fighting) in->on = false; return;
        case 12510: back_to_title = true; if (fighting) in->on = false; return;
        case 10810: if (teleport_from(in, P(0), P(1), P(2), P(3) - 1)) return; break;
        case 10820: V(P(0)) = map->id; V(P(1)) = hero.x; V(P(2)) = hero.y; mem_map = map->id; for (int i = 0; i < 3; i++) changed_vars(P(i), P(i)); break;
        case 10840: boat_on_off(); break;
        case 10830: if (teleport_from(in, V(P(0)), V(P(1)), V(P(2)), -1)) return; break;
        case 10860: { chara_t *e = who(P(0), f->event); if (e) { e->x = P(1) ? V(P(2)) : P(2); e->y = P(1) ? V(P(3)) : P(3); e->left = 0; e->jumping = false; } break; }
        case 10870: { chara_t *a = who(P(0), f->event), *b = who(P(1), f->event); if (a && b) { int x = a->x, y = a->y; a->x = b->x; a->y = b->y; b->x = x; b->y = y; a->left = b->left = 0; } break; }
        case 10910: V(P(3)) = terrain_at(P(0) ? V(P(1)) : P(1), P(0) ? V(P(2)) : P(2)); changed_vars(P(3), P(3)); break;
        case 10920: { int x = P(0) ? V(P(1)) : P(1), y = P(0) ? V(P(2)) : P(2), id = 0; for (int i = 0; i < n_events; i++) if (events[i].x == x && events[i].y == y) id = events[i].id; V(P(3)) = id; changed_vars(P(3), P(3)); break; }
        case 11010: { int t = P(0) < 0 ? transition[0] : P(0); dark = true; go_dark(t); break; }
        case 11020: { int t = P(0) < 0 ? transition[1] : P(0); dark = false; go_light(t); break; }
        case 11030: tone.to_r = P(0); tone.to_g = P(1); tone.to_b = P(2); tone.to_s = P(3); tone.time = P(4) * 6; if (P(5)) in->wait = P(4) * 6; break;
        case 11040: flash_rgb[0] = P(0); flash_rgb[1] = P(1); flash_rgb[2] = P(2); flash = P(3); flash_time = P(4) * 6; if (P(5)) in->wait = P(4) * 6; break;
        case 11050: shake_power = P(0); shake_speed = P(1); shake_time = P(2) * 6; if (P(3)) in->wait = P(2) * 6; break;
        case 11060: switch (P(0)) {
            case 0: pan_locked = true; break; case 1: pan_locked = false; break;
            case 2: { int d = P(1), n = P(2) * STEP; pan_speed = 2 << P(3); if (d == UP) pan_to_y -= n; else if (d == RIGHT) pan_to_x += n; else if (d == DOWN) pan_to_y += n; else pan_to_x -= n; if (P(4)) in->wait = pan_wait(); break; }
            case 3: pan_speed = 2 << P(3); pan_to_x = pan_to_y = 0; if (P(4)) in->wait = pan_wait(); } break;
        case 11070: weather = P(0); weather_power = P(1); break;
        case 11110: pic_show(p, c->n); break;
        case 11120: pic_move(p, c->n); if (P(15)) in->wait = P(14) * 6; break;
        case 11130: pic_erase(P(0)); break;
        case 11210: { chara_t *e = who(P(1), f->event); int t = anim_start(P(0), e, P(3)); if (P(2)) in->wait = t; break; }
        case 11320: { chara_t *e = who(P(0), f->event); if (e) { e->flash_rgb[0] = P(1); e->flash_rgb[1] = P(2); e->flash_rgb[2] = P(3); e->flash = P(4); e->flash_time = P(5) * 6; flashes = MAX(flashes, P(5) * 6); } if (P(6)) in->wait = P(5) * 6; break; }
        case 11510: song_play(P(c->n - 1), P(1), P(2), P(0)); song_side(P(3)); break;
        case 11520: song_fade(P(0)); break;
        case 11530: song_keep(); break;
        case 11540: song_kept(); break;
        case 11550: sound_play(P(c->n - 1), P(0), P(1), P(2)); break;
        case 10690: if (P(0) >= 0 && P(0) < 6) transition[P(0)] = P(1); break;
        case 10660: if (P(0) >= 0 && P(0) < 7) sys_music[P(0) + 1] = (noise_t){P(c->n - 1), P(2), MIN(255, P(3))}; break;
        case 10670: case 11840: break;
        case 11740: { extern int fight_steps; fight_steps = MAX(0, P(0)); break; }
        case 11720: { extern void screen_pano(int n, const int32_t *p); screen_pano(P(c->n - 1), p); break; }
        case 11560: { extern void movie_play(int n, int x, int y, int w, int h); movie_play(P(c->n - 1), P(0) ? V(P(1)) : P(1), P(0) ? V(P(2)) : P(2), P(3), P(4)); break; }
        case 11710: chipset_change(P(0)); break;
        case 11750: { extern void tile_swap(bool upper, int was, int now); tile_swap(P(0), P(1), P(2)); break; }
        case 11310: hero.hidden = !P(0); break;
        case 11330: { chara_t *e = who(P(0), f->event); if (e) route_force(e, c, p); break; }
        case 11340: in->wait_routes = true; break;
        case 11350: routes_halt(); break;
        case 11410: in->wait = P(0) ? P(0) * 6 : 1; break;
        case 11610: in->key_var = P(0); in->key_p = p; in->key_n = c->n; in->key_wait = true; if (game->newer == 2 && c->n > 10 && P(8)) missing("how long a key took, variable", P(7)); if (P(1)) { V(P(0)) = 0; pressed = (joypad_buttons_t){0}; return; } break;   /* one that begins to wait takes this tick's presses from everybody after it: RM2k's */
        case 12010: { bool yes = false; chara_t *e;
            switch (P(0)) {
            case 0: yes = switches[in_(P(1), 5001)] == (P(2) == 0); break;
            case 1: yes = cmp(V(P(1)), P(2) ? V(P(3)) : P(3), P(4)); break;
            case 10: yes = P(2) ? clock2.left / 60 <= P(1) : clock2.left / 60 >= P(1); break;
            case 2: yes = P(2) ? timer_left / 60 <= P(1) : timer_left / 60 >= P(1); break;
            case 3: yes = P(2) ? gold <= P(1) : gold >= P(1); break;
            case 4: yes = (items[in_(P(1), 1000)] + worn_count(P(1)) > 0) == (P(2) == 0); break;
            case 5: { man_t *m = &men[P(1) & 63]; switch (P(2)) { case 0: yes = in_party(P(1)); break; case 1: yes = !strcmp(m->name, text_of(f, c)); break; case 2: yes = m->level >= P(3); break; case 3: yes = m->hp >= P(3); break; case 4: yes = man_knows(m, P(3)); break; case 5: for (int k = 0; k < 5; k++) yes |= m->equip[k] == P(3); break; case 6: yes = P(3) > 0 && m->states >> (P(3) - 1) & 1; break; } break; }
            case 6: e = who(P(1), f->event); yes = e && e->face == P(2); break;
            case 8: yes = in->by_key; break;
            default: missing("a branch", P(0)); }
            if (!yes) { skip_to(f, ind, 22010, 22011, 22011); if (f->at < f->n) f->at++; } break; }
        case 22010: skip_to(f, ind, 22011, 22011, 22011); break;
        case 12120: for (int i = 0; i < f->n; i++) if (f->cmds[i].code == 12110 && ((const int32_t *)AT(f->base, f->cmds[i].params))[0] == P(0)) { f->at = i; break; } break;
        case 12210: break;
        case 22210: { int i = f->at - 1; while (i > 0 && !(f->cmds[i].code == 12210 && f->cmds[i].indent == ind)) i--; f->at = i + 1; break; }
        case 12220: for (; f->at < f->n; f->at++) if (f->cmds[f->at].code == 22210 && f->cmds[f->at].indent < ind) { f->at++; break; } break;
        case 12310: in->on = false; return;
        case 12320: { chara_t *e = who(10005, f->event); if (e) { e->erased = true; must_refresh = true; } break; }
        case 12330: { const void *base = NULL; const cmd_t *to = NULL; int n = 0, ev = f->event;
            if (P(0) == 0) { const common_t *k = common_event(P(1)); if (k) { base = game; to = AT(game, k->cmds); n = k->n; } }
            else { int id = P(0) == 1 ? P(1) : V(P(1)), pg = P(0) == 1 ? P(2) : V(P(2)); chara_t *e = who(id, f->event);
                if (e && pg >= 1 && pg <= e->ev->n_pages) { const page_t *q = (const page_t *)AT(map, e->ev->pages) + pg - 1; base = map; to = AT(map, q->cmds); n = q->n_cmds; ev = e->id; } }
            if (to && in->depth < 23) in->stack[++in->depth] = (frame_t){base, to, n, 0, ev};
            break; }
        case 1005: { const common_t *k = common_event(P(0)); if (k && in->depth < 23) in->stack[++in->depth] = (frame_t){game, AT(game, k->cmds), k->n, 0, f->event}; break; }
        case 13310: if (!battle_asks(p, c->n)) { skip_to(f, ind, 23310, 23311, 23311); if (f->at < f->n) f->at++; } break;
        case 23310: skip_to(f, ind, 23311, 23311, 23311); break;
        case 23311: break;
        default: if (fighting && battle_command(in, c->code, p, c->n)) break; missing("command", c->code);
        }
    }
}
