/* RM2k's screens, where it puts them. Each is a function that keeps the
 * screen until it is left: it paints when something changes, and waits. */
#include "db.h"
#include <stdarg.h>
static int beat; static bool dirty;
static void sheet_only(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); ui_draw(); }
/* A frame goes by; true when it has to be painted again. */
static bool turn(void) { present(sheet_only); beat++; bool d = dirty || beat % 10 == 0; dirty = false; return d; }
static void text(int x, int y, int c, const char *f, ...) { char t[96]; va_list a; va_start(a, f); vsnprintf(t, sizeof t, f, a); va_end(a); ui_text(x, y, c, t); }
static void money(int right, int y, int n) { const char *g = word(T_GOLD); ui_right(right, y, 1, g); ui_num(right - ui_width(g), y, 0, n); }
void gold_window(int x, int y, int w) { ui_window(x, y, w, 32); money(x + w - 8, y + 10, gold); }
static void help(const char *s) { ui_window(0, 0, SW, 32); ui_text(8, 10, 0, s); }
static int step(int at, int n, int cols) {           /* a cursor over n things in columns */
    int was = at; if (!n) return 0;
    if (nav_down && at + cols < n) at += cols; else if (nav_down && cols == 1 && pressed.d_down) at = 0;
    if (nav_up && at >= cols) at -= cols; else if (nav_up && cols == 1 && pressed.d_up && was == 0) at = n - 1;
    if (cols > 1) { if (nav_right && at + 1 < n) at++; if (nav_left && at > 0) at--; } if (at != was) { se(SE_CURSOR); dirty = true; } return at;
}
static void gauge(int x, int y, const char *name, int v, int top) { char t[8]; ui_text(x, y, 1, name); snprintf(t, 8, "%3d", v); ui_text(x + 12, y, v == 0 ? 5 : v <= top / 4 ? 4 : 0, t); ui_text(x + 30, y, 0, "/"); snprintf(t, 8, "%3d", top); ui_text(x + 36, y, 0, t); }
static void state_of(const man_t *m, int x, int y) { int s = man_shown_state(m->states); if (s) ui_text(x, y, STATE(s)->color, STR(STATE(s)->name)); else ui_text(x, y, 0, word(T_NORMAL_STATUS)); }
static void level_of(const man_t *m, int x, int y) { ui_text(x, y, 1, word(T_LVL_SHORT)); text(x + 12, y, 0, "%2d", m->level); }
static void party_window(int x, int y, int w, int h, int at) {
    ui_window(x, y, w, h); if (at >= 0) ui_cursor(x + 4 + 52, y + 8 + at * 58, w - 64, 48, beat); if (at == -2) for (int i = 0; i < n_party; i++) ui_cursor(x + 56, y + 8 + i * 58, w - 64, 48, beat);
    for (int i = 0; i < n_party; i++) {
        man_t *m = &men[party[i]]; int id = party[i], Y = y + 8 + i * 58, X = x + 8 + 56; ui_face(m->face, m->face_index, x + 12, Y, false);
        ui_text(X, Y + 2, 0, m->name); if (w > 200) ui_text(X + 88, Y + 2, 0, m->title); level_of(m, X, Y + 18); state_of(m, X + 42, Y + 18);
        if (w > 200) { text(X, Y + 34, 1, "%s", word(T_EXP_SHORT)); if (m->level < PERSON(id)->top) text(X + 12, Y + 34, 0, "%6ld/%6d", m->exp, man_exp_for(id, m->level + 1)); else text(X + 12, Y + 34, 0, "------/------"); gauge(X + 106, Y + 18, word(T_HP_SHORT), m->hp, man_stat(m, HP)); gauge(X + 106, Y + 34, word(T_SP_SHORT), m->sp, man_stat(m, SP)); }
        else { gauge(X, Y + 34, word(T_HP_SHORT), m->hp, man_stat(m, HP)); gauge(X + 58, Y + 34, word(T_SP_SHORT), m->sp, man_stat(m, SP)); }
    }
}
/* Whose turn: somebody of the party, or -1. */
void anim_sound(int id);
static int pick_from;                                /* whose turn it is to be under the cursor first */
static int pick_man(int x, int w, bool all, void (*rest)(void)) {
    int at = pick_from < n_party ? pick_from : 0; pick_from = 0; dirty = true;
    while (true) { if (turn()) { ui_begin(); if (rest) rest(); party_window(x, 0, w, SH, all ? -2 : at); } if (!all) at = step(at, n_party, 1); if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a) return at; }
}
static int list[1000], n_list;
static void item_list(int y, int h, int at, int top, bool (*good)(int)) {
    ui_window(0, y, SW, h); int rows = (h - 16) / 16;
    for (int i = top * 2; i < n_list && i < (top + rows) * 2; i++) {
        int x = 8 + (i & 1) * 160, Y = y + 10 + (i / 2 - top) * 16, id = list[i]; if (i == at) ui_cursor(x - 4, Y - 2, 152, 16, beat);
        if (id) { int c = good(id) ? 0 : 3; ui_text(x, Y, c, STR(ITEM(id)->name)); text(x + 120, Y, c, ":%3d", items[id]); }
    }
    if (n_list == 0 || at >= n_list) ui_cursor(4, y + 8, 152, 16, beat); if (top) ui_arrow(152, y, 1); if ((top + rows) * 2 < n_list) ui_arrow(152, y + h - 8, 0);
}
static int scrolled(int at, int top, int rows, int cols) { int r = at / cols; return r < top ? r : r >= top + rows ? r - rows + 1 : top; }
static void owned(bool (*in)(int)) { n_list = 0; for (int i = 1; i < 1000; i++) if (items[i] && (!in || in(i))) list[n_list++] = i; }
static int using_item, using_skill; static man_t *caster;
static void item_side(void) { ui_window(0, 0, 136, 32); ui_text(8, 10, 0, STR(ITEM(using_item)->name)); ui_window(0, 32, 136, 32); ui_text(8, 42, 1, word(T_POSSESSED_ITEMS)); ui_num(128, 42, 0, items[using_item]); }
static void skill_side(void) { ui_window(0, 0, 136, 32); ui_text(8, 10, 0, STR(SKILL(using_skill)->name)); ui_window(0, 32, 136, 32); ui_text(8, 42, 1, word(T_SP_COST)); ui_num(128, 42, 0, skill_cost(caster, using_skill)); }
static bool good_item(int id) { return item_usable(id, false); }
bool leave_menu;
void menu_items(void) {
    int at = 0, top = 0; owned(NULL); dirty = true;
    while (true) {
        if (turn()) { ui_begin(); help(n_list ? STR(ITEM(list[at])->about) : ""); item_list(32, 208, at, top, good_item); }
        at = step(at, n_list, 2); top = scrolled(at, top, 12, 2);
        if (pressed.b) { se(SE_BACK); return; }
        if (!pressed.a || !n_list) continue;
        int id = list[at]; const item_t *t = ITEM(id); if (!item_usable(id, false)) { se(SE_NO); continue; }
        if (t->type == IT_SWITCH || (t->type == IT_SPECIAL && SKILL(t->skill)->type == 3)) { if (t->type == IT_SWITCH) se(SE_OK); else noise_play(SKILL(t->skill)->sound); switches[(t->type == IT_SWITCH ? t->sw : SKILL(t->skill)->sw) % 5001] = 1; if (t->uses) item_add(id, -1); must_refresh = leave_menu = true; return; }
        se(SE_OK); using_item = id; bool all = t->type == IT_MEDICINE ? t->flags & I_PARTY : t->type == IT_SPECIAL && SKILL(t->skill)->scope == TO_PARTY; int k;
        while (items[id] && (k = pick_man(136, 184, all, item_side)) >= 0) {
            bool ok = false; if (all) for (int i = 0; i < n_party; i++) ok |= item_use(id, &men[party[i]]); else ok = item_use(id, &men[party[k]]);
            if (ok) { if (t->type == IT_SPECIAL) anim_sound(SKILL(t->skill)->anim); else se(SE_ITEM); if (t->uses) item_add(id, -1); } else se(SE_NO); }
        owned(NULL); at = MIN(at, MAX(0, n_list - 1)); dirty = true;
    }
}
static void menu_skills(man_t *m) {
    int at = 0, top = 0; dirty = true; caster = m; n_list = 0; for (int i = 1; i < 416 && i < (int)db->t[1].n; i++) if (man_knows(m, i)) list[n_list++] = i;
    while (true) {
        if (turn()) {
            ui_begin(); help(n_list ? STR(SKILL(list[at])->about) : ""); ui_window(0, 32, SW, 32); ui_text(8, 42, 0, m->name); level_of(m, 88, 42); state_of(m, 132, 42); gauge(192, 42, word(T_HP_SHORT), m->hp, man_stat(m, HP)); gauge(258, 42, word(T_SP_SHORT), m->sp, man_stat(m, SP));
            ui_window(0, 64, SW, 176); for (int i = top * 2; i < n_list && i < (top + 10) * 2; i++) { int x = 8 + (i & 1) * 160, y = 74 + (i / 2 - top) * 16, c = skill_usable(m, list[i], false) ? 0 : 3; if (i == at) ui_cursor(x - 4, y - 2, 152, 16, beat); ui_text(x, y, c, STR(SKILL(list[i])->name)); text(x + 120, y, c, "-%3d", skill_cost(m, list[i])); }
            if (!n_list) ui_cursor(4, 72, 152, 16, beat); }
        at = step(at, n_list, 2); top = scrolled(at, top, 10, 2); if (pressed.b) { se(SE_BACK); return; } if (!pressed.a || !n_list) continue;
        int id = list[at], k; const skill_t *s = SKILL(id); if (!skill_usable(m, id, false)) { se(SE_NO); continue; } if (s->type == 3) noise_play(s->sound); else if (s->scope != TO_SELF) se(SE_OK); using_skill = id;
        if (s->type == 3) { man_sp(m, -skill_cost(m, id)); switches[in_(s->sw, 5001)] = 1; must_refresh = leave_menu = true; return; }
        if (s->scope == TO_SELF) { if (skill_use(m, id, m)) { anim_sound(s->anim); man_sp(m, -skill_cost(m, id)); } else se(SE_NO); continue; }
        while (m->sp >= skill_cost(m, id) && (k = pick_man(136, 184, s->scope == TO_PARTY, skill_side)) >= 0) { bool ok = false; if (s->scope == TO_PARTY) for (int i = 0; i < n_party; i++) ok |= skill_use(m, id, &men[party[i]]); else ok = skill_use(m, id, &men[party[k]]); if (ok) { anim_sound(s->anim); man_sp(m, -skill_cost(m, id)); } else se(SE_NO); }
        dirty = true;
    }
}
static man_t *wearer; static int slot_;
static bool fits(int id) { int t = ITEM(id)->type; if (!man_can_wear(wearer - men, id)) return false; bool two = PERSON(wearer - men)->flags & 1; return slot_ == 0 ? t == IT_WEAPON : slot_ == 1 ? (two ? t == IT_WEAPON : t == IT_SHIELD) : t == slot_ + 1; }
static bool yes(int id) { return true; }
static void menu_wear(int k) {
    int at = 0, sub = -1, top = 0; dirty = true;
    while (true) {
        man_t *m = wearer = &men[party[k]]; int id = m - men; slot_ = at; owned(fits); list[n_list++] = 0;
        if (turn()) {
            int now[4], then[4]; for (int i = 0; i < 4; i++) now[i] = then[i] = man_stat(m, ATK + i);
            if (sub >= 0) { man_t t = *m; uint16_t was = m->equip[at]; m->equip[at] = list[sub]; for (int i = 0; i < 4; i++) then[i] = man_stat(m, ATK + i); m->equip[at] = was; (void)t; }
            int shown = sub >= 0 ? list[sub] : m->equip[at]; ui_begin(); help(shown ? STR(ITEM(shown)->about) : ""); ui_window(0, 32, 124, 96); ui_text(8, 42, 0, m->name);
            static const int name[4] = {T_ATTACK, T_DEFENSE, T_SPIRIT, T_AGILITY}; for (int i = 0; i < 4; i++) { int y = 58 + 16 * i; ui_text(8, y, 1, word(name[i])); ui_num(86, y, 0, now[i]); if (sub >= 0) { ui_text(89, y, 1, ">"); ui_num(116, y, then[i] > now[i] ? 2 : then[i] < now[i] ? 3 : 0, then[i]); } }
            ui_window(124, 32, 196, 96); static const int part[5] = {T_WEAPON, T_SHIELD, T_ARMOR, T_HELMET, T_ACCESSORY}; for (int i = 0; i < 5; i++) { int y = 42 + 16 * i; if (i == at) ui_cursor(128, y - 2, 188, 16, sub < 0 ? beat : 0); ui_text(132, y, 1, word(i == 1 && PERSON(id)->flags & 1 ? T_WEAPON : part[i])); if (m->equip[i]) ui_text(192, y, 0, STR(ITEM(m->equip[i])->name)); }
            item_list(128, 112, sub >= 0 ? sub : -1, top, yes); }
        if (sub < 0) {
            at = step(at, 5, 1); if (pressed.b) { se(SE_BACK); return; } if (nav_right && n_party > 1) { k = (k + 1) % n_party; se(SE_CURSOR); dirty = true; } if (nav_left && n_party > 1) { k = (k + n_party - 1) % n_party; se(SE_CURSOR); dirty = true; }
            if (pressed.a) { if (PERSON(id)->flags & 2 || (m->equip[at] && ITEM(m->equip[at])->flags & I_CURSED)) se(SE_NO); else { se(SE_OK); sub = 0; top = 0; dirty = true; } }
        } else { sub = step(sub, n_list, 2); top = scrolled(sub, top, 6, 2); if (pressed.b) { se(SE_BACK); sub = -1; dirty = true; } else if (pressed.a) { se(SE_OK); man_wear(m, at, list[sub]); sub = -1; dirty = true; } }
    }
}
static int choose(const char *title, const char *const *what, int n, int x, int y, int w) {
    int at = 0; dirty = true;
    while (true) { if (turn()) { ui_begin(); if (title) { int tw = ui_width(title) + 16; ui_window((SW - tw) / 2, 72, tw, 32); ui_text((SW - tw) / 2 + 8, 82, 0, title); } ui_window(x, y, w, 16 * n + 16); for (int i = 0; i < n; i++) { if (i == at) ui_cursor(x + 4, y + 8 + 16 * i, w - 8, 16, beat); ui_text(x + 8, y + 10 + 16 * i, 0, what[i]); } } at = step(at, n, 1); if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a) { se(SE_OK); return at; } }
}
#ifdef PLAY
extern volatile int play_screen, play_at;
#define SCREEN(n) (play_screen = (n))
#else
#define SCREEN(n) ((void)0)
#endif
static int slots(const char *title, bool load_) {
    int at = 0; slot_t s[3]; for (int i = 0; i < 3; i++) s[i] = save_look(i); dirty = true;
    while (true) {
        if (turn()) { ui_begin(); help(title); for (int i = 0; i < 3; i++) { int y = 40 + 64 * i, c = s[i].there || !load_ ? 0 : 3; ui_window(0, y, SW, 64); if (i == at) ui_cursor(8, y + 8, ui_width(word(T_FILE)) + 24, 16, beat); text(12, y + 10, c, "%s %d", word(T_FILE), i + 1); if (s[i].there) { ui_text(12, y + 26, 0, s[i].name); ui_text(12, y + 42, 1, word(T_LVL_SHORT)); text(24, y + 42, 0, "%2d", s[i].level); ui_text(54, y + 42, 1, word(T_HP_SHORT)); text(66, y + 42, 0, "%3d", s[i].hp); for (int k = 0; k < s[i].n; k++) ui_face(s[i].face[k], s[i].index[k], 100 + 56 * k, y + 8, false); } } }
        at = step(at, 3, 1); if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a) { if (load_ && !s[at].there) { se(SE_NO); continue; } se(SE_OK); return at; }
    }
}
bool menu_save(void) { SCREEN(2); int k = slots(word(T_SAVE_GAME_MESSAGE), false); SCREEN(0); if (k < 0) return false; int r = save_write(k);
    if (r != 1) { const char *ok[1] = {word(T_YES)}; se(SE_NO); choose(r ? "Saved, but not the scene: it is too long." : "It is too long for the cartridge: not saved.", ok, 1, 136, 120, 48); }
    return r; }
bool menu_load(void) { int k = slots(word(T_LOAD_GAME_MESSAGE), true); return k >= 0 && save_read(k); }
extern bool back_to_title, may_save;
static bool can_save(void) { return may_save && PLACE(map->id)->save; }   /* an event may forbid it, and a map */
/* RM2k's five options, ours for the settings and the debug menu, and the money, with the cursor on one: they stay while one of the party is picked. */
static int option; static void menu_settings(void); static bool in_menu; void menu_debug(void);   /* the debug menu may be opened from here, and opens this one */
bool fight_waits;                                    /* RPG Maker 2003's: whether time stands still in a fight while one chooses */
enum { O_ITEMS = 1, O_SKILLS, O_WEAR, O_SAVE, O_STATUS, O_WAIT = 8, O_SETTINGS = 20, O_DEBUG, O_LEAVE };
static int options(uint8_t *k) { int n = 0; for (int i = 0; i < 8 && db->menu[i]; i++) k[n++] = db->menu[i]; k[n++] = O_SETTINGS;
#ifndef RELEASE
    k[n++] = O_DEBUG;
#endif
    k[n++] = O_LEAVE; return n; }
static bool option_off(int k) { return k == O_SAVE ? !can_save() : (k <= O_WEAR || k == O_STATUS) && !n_party; }
static void options_side(void) {
    uint8_t k[12]; int n = options(k); ui_window(0, 0, 88, 16 + 16 * n);
    for (int i = 0; i < n; i++) { const char *w = k[i] == O_ITEMS ? word(T_COMMAND_ITEM) : k[i] == O_SKILLS ? word(T_COMMAND_SKILL) : k[i] == O_WEAR ? word(T_MENU_EQUIPMENT) : k[i] == O_SAVE ? word(T_MENU_SAVE) : k[i] == O_STATUS ? STR(db->w_status) : k[i] == O_WAIT ? STR(fight_waits ? db->w_wait : db->w_active) : k[i] == O_SETTINGS ? "Settings" : k[i] == O_DEBUG ? "Debug" : word(T_MENU_QUIT);
        if (i == option) ui_cursor(4, 8 + 16 * i, 80, 16, beat); ui_text(8, 10 + 16 * i, option_off(k[i]) ? 3 : 0, w); }
    gold_window(0, 208, 88);
}
/* All that one of them is, RPG Maker 2003's. */
static void menu_status(int k) {
    dirty = true;
    while (true) {
        man_t *m = &men[party[k]]; const person_t *q = PERSON(party[k]);
        if (turn()) {
            ui_begin(); ui_window(0, 0, 124, 208); ui_face(m->face, m->face_index, 8, 8, false); const char *w[4] = {"Name", STR(db->w_class), "Title", "State"}; for (int i = 0; i < 4; i++) ui_text(8, 58 + 32 * i, 1, i == 1 && !w[1][0] ? "Class" : w[i]);
            ui_text(44, 74, 0, m->name); ui_text(44, 106, 0, STR(q->class_)); ui_text(44, 138, 0, m->title); state_of(m, 44, 170); ui_text(8, 186, 1, word(T_LEVEL)); ui_num(86, 186, 0, m->level); gold_window(0, 208, 124);
            ui_window(124, 0, 196, 64); for (int i = 0; i < 3; i++) { int y = 10 + 16 * i, v = i ? m->sp : m->hp, top = i ? man_stat(m, SP) : man_stat(m, HP); ui_text(133, y, 1, word(i == 0 ? T_HEALTH_POINTS : i == 1 ? T_SPIRIT_POINTS : T_EXP_SHORT)); ui_text(222, y, 0, "/");
                if (i < 2) { ui_num(222, y, v == 0 && !i ? 5 : v <= top / 4 ? 4 : 0, v); ui_num(270, y, 0, top); } else if (m->level < q->top) { ui_num(222, y, 0, m->exp); ui_num(270, y, 0, man_exp_for(party[k], m->level + 1)); } else { ui_right(222, y, 0, "------"); ui_right(270, y, 0, "------"); } }
            ui_window(124, 64, 196, 80); for (int i = 0; i < 4; i++) { ui_text(132, 74 + 16 * i, 1, word(T_ATTACK + i)); ui_num(222, 74 + 16 * i, 0, man_stat(m, ATK + i)); }
            ui_window(124, 144, 196, 96); for (int i = 0; i < 5; i++) { ui_text(132, 154 + 16 * i, 1, word(i == 1 && q->flags & 1 ? T_WEAPON : T_WEAPON + i)); if (m->equip[i]) ui_text(192, 154 + 16 * i, 0, STR(ITEM(m->equip[i])->name)); }
        }
        if (pressed.b) { se(SE_BACK); return; } int d = pressed.d_right ? 1 : pressed.d_left ? n_party - 1 : 0; if (d && n_party > 1) { se(SE_CURSOR); k = (k + d) % n_party; pick_from = k; dirty = true; }
    }
}
void menu_main(void) {
    uint8_t o[12]; int at = 0, n = options(o); dirty = true; leave_menu = false; pick_from = 0; se(SE_OK);
    while (!leave_menu) {
        option = at; if (turn()) { ui_begin(); options_side(); party_window(88, 0, 232, SH, -1); }
        at = step(at, n, 1); if (pressed.b) { se(SE_BACK); break; } if (!pressed.a) continue; int what = o[at];
        if (option_off(what)) { se(SE_NO); continue; } se(SE_OK); int k;
        if (what == O_ITEMS) menu_items();
        if (what == O_SKILLS || what == O_WEAR || what == O_STATUS) while (!leave_menu && (k = pick_man(88, 232, false, options_side)) >= 0) { pick_from = k; if (what == O_SKILLS) { if (men[party[k]].states & 1) { se(SE_NO); continue; } se(SE_OK); menu_skills(&men[party[k]]); pick_from = k; } else if (what == O_WEAR) { se(SE_OK); menu_wear(k); pick_from = k; } else { se(SE_OK); pick_from = k; menu_status(k); dirty = true; } }
        pick_from = 0;
        if (what == O_SAVE) menu_save();
        if (what == O_WAIT) fight_waits = !fight_waits;
        if (what == O_SETTINGS) menu_settings();
        if (what == O_DEBUG) { in_menu = true; menu_debug(); in_menu = false; }
        if (what == O_LEAVE) { const char *q[2] = {word(T_YES), word(T_NO)}; if (choose(word(T_EXIT_GAME_MESSAGE), q, 2, 136, 120, 48) == 0) { back_to_title = true; break; } }
        dirty = true;
    }
    ui_begin(); pressed = (joypad_buttons_t){0};
}
/* What a thing would do to somebody's four numbers, put on in the place of what they have. */
static int gain(const man_t *m, int id) {
    const item_t *t = ITEM(id); int slot = t->type - IT_WEAPON, was = 0, is = 0;
    for (int k = ATK; k < ATK + 4; k++) {
#define ADDS(q) (k == ATK ? (q)->atk : k == DEF ? (q)->def : k == SPI ? (q)->spi : (q)->agi)
        int a = man_base(m, k), b; for (int i = 0; i < 5; i++) if (m->equip[i]) a += ADDS(ITEM(m->equip[i])); b = a + ADDS(t); if (m->equip[slot]) b -= ADDS(ITEM(m->equip[slot]));
        if (slot < 2 && m->equip[!slot] && ((slot == 1 && ITEM(m->equip[0])->flags & I_TWO_HANDS) || (slot == 0 && t->flags & I_TWO_HANDS))) b -= ADDS(ITEM(m->equip[!slot]));
        was += MAX(1, MIN(999, a)); is += MAX(1, MIN(999, b));
    }
    return is - was;
}
/* The party in a shop: who can use the thing walks, and a mark says whether it is better than what they wear. */
static void shop_party(int id) {
    extern void ui_chara(int k, int n, int index, int pose, int x, int y, bool grey), ui_mark(int row, int phase, int x, int y); int phase = beat / 10 % 4;
    for (int i = 0; i < n_party; i++) {
        const man_t *m = &men[party[i]]; int t = id ? ITEM(id)->type : 0; bool worn = t >= IT_WEAPON && t <= IT_OTHER, can = !id || man_can_wear(party[i], id); ui_chara(i, m->sheet, m->sheet_index, can ? phase == 3 ? 1 : phase : 1, 192 + 32 * i, 40, !can);
        if (!id || !can || !worn) continue;
        bool has = false; for (int k = 0; k < 5; k++) has |= m->equip[k] == id; int g = has ? 0 : gain(m, id); ui_mark(has ? 3 : g > 0 ? 0 : g < 0 ? 2 : 1, has && phase == 3 ? 1 : phase, 212 + 32 * i, 64);
    }
}
static int shop_word(int kind, int k) { return T_SHOP_GREETING1 + kind * 11 + k; }
void menu_shop(int kind, int what, const int32_t *goods, int n, bool *bought) {
    int mode = what == 0 ? 0 : what == 1 ? 1 : 2, at = 0, top = 0, count = 1, sell_at = 0, sell_top = 0, said = shop_word(kind, 0), timer = 0; *bought = false; dirty = true;   /* 0 buy, sell or leave; 1 buy; 2 sell; 3 how many to buy; 4 to sell; 5 done */
    int back = 0, last = 0; extern void ui_charas_free(void);
    while (true) {
        int id = mode == 5 ? last : mode == 1 || mode == 3 || (mode == 5 && back == 1) ? (n ? goods[at] : 0) : mode == 2 || mode == 4 ? (n_list ? list[sell_at] : 0) : 0; if (mode == 2) { owned(NULL); sell_at = MIN(sell_at, MAX(0, n_list - 1)); }
        if (turn()) {
            ui_begin(); help(id ? STR(ITEM(id)->about) : "");
            if (mode == 2) item_list(32, 128, sell_at, sell_top, yes);
            else if (mode == 0) ui_window(0, 32, SW, 128);
            else {
                ui_window(0, 32, 184, 128);
                if (mode == 1) for (int i = top; i < n && i < top + 7; i++) { int y = 42 + 16 * (i - top), c = ITEM(goods[i])->price <= gold && items[goods[i]] < 99 ? 0 : 3; if (i == at) ui_cursor(4, y - 2, 176, 16, beat); ui_text(8, y, c, STR(ITEM(goods[i])->name)); ui_num(176, y, c, ITEM(goods[i])->price); }
                if (mode == 3 || mode == 4) { ui_text(8, 74, 0, STR(ITEM(id)->name)); ui_text(140, 74, 0, "x"); ui_cursor(154, 72, 20, 16, beat); ui_num(170, 74, 0, count); money(176, 106, count * (mode == 3 ? ITEM(id)->price : ITEM(id)->price / 2)); }
                ui_window(184, 32, 136, 48); ui_window(184, 80, 136, 32 + 16); ui_text(192, 90, 1, word(T_POSSESSED_ITEMS)); ui_num(312, 90, 0, id ? items[id] : 0); ui_text(192, 106, 1, word(T_EQUIPPED_ITEMS)); ui_num(312, 106, 0, id ? worn_count(id) : 0); gold_window(184, 128, 136);
                shop_party(id);
            }
            ui_window(0, 160, SW, 80); ui_text(8, 170, 0, word(said)); if (mode == 0) for (int i = 0; i < 3; i++) { if (i == at) ui_cursor(4, 184 + 16 * i, 312, 16, beat); ui_text(20, 186 + 16 * i, 0, word(shop_word(kind, 2 + i))); }
        }
        switch (mode) {
        case 0: at = step(at, 3, 1); if (pressed.b || (pressed.a && at == 2)) { se(SE_BACK); ui_charas_free(); ui_begin(); pressed.a = pressed.b = 0; return; } if (pressed.a) { se(SE_OK); mode = at + 1; said = shop_word(kind, mode == 1 ? 5 : 8); at = 0; top = 0; dirty = true; if (mode == 2) owned(NULL); } break;
        case 1: at = step(at, n, 1); top = scrolled(at, top, 7, 1); if (pressed.b) { se(SE_BACK); if (what == 1) { ui_charas_free(); ui_begin(); pressed.b = 0; return; } mode = 0; at = 0; said = shop_word(kind, 1); dirty = true; } else if (pressed.a && n) { if (ITEM(goods[at])->price > gold || items[goods[at]] >= 99) se(SE_NO); else { se(SE_OK); mode = 3; count = 1; said = shop_word(kind, 6); dirty = true; } } break;
        case 2: sell_at = step(sell_at, n_list, 2); sell_top = scrolled(sell_at, sell_top, 7, 2); if (pressed.b) { se(SE_BACK); if (what == 2) { ui_charas_free(); ui_begin(); pressed.b = 0; return; } mode = 0; at = 1; said = shop_word(kind, 1); dirty = true; } else if (pressed.a && n_list) { if (!ITEM(list[sell_at])->price) se(SE_NO); else { se(SE_OK); mode = 4; count = 1; said = shop_word(kind, 9); dirty = true; } } break;
        case 3: case 4: { int p = ITEM(id)->price, most = mode == 3 ? MIN(99 - items[id], p ? gold / p : 99) : items[id], was = count; if (nav_right) count++; if (nav_left) count--; if (nav_up) count += 10; if (nav_down) count -= 10; count = MAX(1, MIN(most, count)); if (was != count) { se(SE_CURSOR); dirty = true; }
            if (pressed.b) { se(SE_BACK); mode -= 2; said = shop_word(kind, mode == 1 ? 5 : 8); dirty = true; } else if (pressed.a) { se(SE_OK); if (mode == 3) { gold -= p * count; item_add(id, count); } else { gold = MIN(999999, gold + p / 2 * count); item_add(id, -count); } *bought = true; last = id; said = shop_word(kind, mode == 3 ? 7 : 10); back = mode - 2; mode = 5; timer = 60; dirty = true; } break; }
        case 5: if (!--timer) { mode = back; said = shop_word(kind, mode == 1 ? 5 : 8); if (mode == 2) owned(NULL); dirty = true; } break;
        }
    }
}
bool start_debug;                                    /* a new game starts in the game's debug room, if its port has one: left and right on the title's first option */
bool menu_title(void) {                              /* true: a saved game goes on */
    int size; image_t *t = db->title >= 0 ? load("title%03d.img", db->title, &size) : NULL; static image_t *shown; static uint16_t *lut; shown = t; if (!lut) lut = malloc_uncached(512);
    if (t) for (int i = 0; i < 256; i++) lut[i] = (t->pal[3 * i] >> 3) << 11 | (t->pal[3 * i + 1] >> 3) << 6 | (t->pal[3 * i + 2] >> 3) << 1 | 1;
    void draw(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); if (shown) { rdpq_set_mode_copy(false); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(lut, 0, 256); surface_t s = surface_make(shown->pix, FMT_CI8, shown->w, shown->h, shown->stride); rdpq_tex_blit(&s, 0, 0, NULL); } ui_draw(); }
    const char *w[2] = {word(T_NEW_GAME), word(T_LOAD_GAME)}; bool any = false; for (int i = 0; i < 3; i++) any |= save_look(i).there; int at = any; char first[48]; bool on = false; song_play(sys_music[0].n, sys_music[0].volume, sys_music[0].tempo, 0);
    while (true) {
        present(draw); if (beat++ % 10 == 0 || dirty) { dirty = false; ui_begin(); snprintf(first, sizeof first, "%s%s", word(T_NEW_GAME), start_debug ? " [Debug]" : ""); w[0] = first; int wide = MAX(ui_width(w[0]), ui_width(w[1])) + 16, x = (SW - wide) / 2; ui_window(x, 148, wide, 48); for (int i = 0; i < 2; i++) { if (i == at) ui_cursor(x + 4, 156 + 16 * i, wide - 8, 16, beat); ui_text(x + 8, 158 + 16 * i, i == 1 && !any ? 3 : 0, w[i]); } }
        if (pressed.start) { se(SE_OK); menu_settings(); dirty = true; continue; }   /* A is what chooses */
        at = step(at, 2, 1);
#ifndef RELEASE
        if (at == 0 && game->debug[0] && (pressed.d_left || pressed.d_right)) { start_debug = !start_debug; se(SE_CURSOR); dirty = true; }
#endif
        if (!pressed.a) continue;
        if (at == 1) { if (!any) { se(SE_NO); continue; } se(SE_OK); if (!menu_load()) { dirty = true; continue; } on = true; } else se(SE_OK);
        break;
    }
    ui_begin(); if (!on) song_fade(800); wait_frames(20, draw);   /* a loaded game has its own song on by now */ rspq_wait(); free(t); pressed = (joypad_buttons_t){0}; return on;
}
void menu_over(void) {
    SCREEN(3);
    int size; image_t *t = db->over >= 0 ? load("over%03d.img", db->over, &size) : NULL; static image_t *shown; shown = t; song_play(sys_music[7].n, sys_music[7].volume, sys_music[7].tempo, 0); ui_begin();
    void draw(void) { rdpq_clear(RGBA32(0, 0, 0, 255)); if (shown) { rdpq_set_mode_copy(false); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(tint_pal(shown, 100, 100, 100, 100, false), 0, 256); surface_t s = surface_make(shown->pix, FMT_CI8, shown->w, shown->h, shown->stride); rdpq_tex_blit(&s, 0, 0, NULL); } }
    do present(draw); while (!pressed.a && !pressed.b && !pressed.start); rspq_wait(); free(t); back_to_title = true;
}
void menu_name(int id, bool letters) {
    static const char *const set = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,-!? <>"; man_t *m = &men[id & 63]; char name[14]; snprintf(name, 13, "%s", letters ? m->name : ""); int at = 0, n = strlen(set); dirty = true; SCREEN(1);
    while (true) {
        if (turn()) { ui_begin(); ui_window(32, 8, 64, 64); ui_face(m->face, m->face_index, 40, 16, false); ui_window(96, 40, 192, 32); text(104, 50, 0, "%s_", name); ui_window(32, 72, 256, 160); for (int i = 0; i < n; i++) { int x = 48 + i % 10 * 22, y = 84 + i / 10 * 18; if (i == at) ui_cursor(x - 4, y - 2, 16, 16, beat); ui_letter(x, y, 0, set[i]); } }
        at = step(at, n, 10); int l = strlen(name);
#ifdef PLAY
        play_at = at;
#endif
        if (pressed.b || (pressed.a && set[at] == '<')) { if (l) { name[l - 1] = 0; se(SE_BACK); dirty = true; } }
        else if (pressed.start || (pressed.a && set[at] == '>')) { if (l) { se(SE_OK); snprintf(m->name, 14, "%s", name); break; } se(SE_NO); }
        else if (pressed.a && l < 12) { name[l] = set[at]; name[l + 1] = 0; se(SE_OK); dirty = true; }
    }
    SCREEN(0); ui_begin(); pressed = (joypad_buttons_t){0};
}

/* --- for looking for what is wrong --- Start opens it, wherever the game is,
 * and what is on stays on until the console is turned off. */
extern bool dbg_fire, dbg_safe, dbg_foes_hp; bool dbg_ghost, dbg_calm; int dbg_speed, dbg_fast = 1;
static const uint32_t *names; static int names_n(int k) { return names[2 * k]; }
static const char *named(int k, int i) { return (const char *)names + ((const uint32_t *)((const char *)names + names[2 * k + 1]))[i]; }
enum { D_SWITCHES, D_VARS, D_MAPS };
/* A long list: left and right go a page. The one taken, or -1. */
static int long_list(int k, const uint16_t *only, int n, int at, const char *title) {
    dirty = true;
    while (true) {
        int top = at / 12 * 12;
        if (turn()) {
            ui_begin(); ui_window(0, 0, SW, 32); text(8, 10, 1, "%s", title); ui_window(0, 32, SW, 208);
            for (int i = top; i < n && i < top + 12; i++) {
                int id = only ? only[i] : i + 1, y = 42 + 16 * (i - top); if (i == at) ui_cursor(4, y - 2, 312, 16, beat); text(8, y, 0, "%04d %s", id, named(k, id));
                if (k == D_SWITCHES) ui_right(312, y, switches[in_(id, 5001)] ? 2 : 3, switches[in_(id, 5001)] ? "ON" : "OFF"); if (k == D_VARS) ui_num(312, y, 0, vars[in_(id, 5001)]);
            }
        }
        int was = at; if (nav_down) at = (at + 1) % n; if (nav_up) at = (at + n - 1) % n; if (nav_right) at = at + 12 < n ? at + 12 : n - 1; if (nav_left) at = MAX(0, at - 12); if (at != was) { se(SE_CURSOR); dirty = true; }
        if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a) { se(SE_OK); return at; }
    }
}
static void change_var(int id) {                     /* up and down one, left and right ten; Z, a hundred at a time */
    dirty = true; int32_t v = vars[id];
    while (true) {
        if (turn()) { ui_begin(); ui_window(40, 88, 240, 64); text(48, 98, 1, "%04d %s", id, named(D_VARS, id)); ui_cursor(180, 120, 96, 16, beat); ui_num(272, 122, 0, v); }
        int by = held.z ? 100 : 1, was = v; if (nav_up) v += by; if (nav_down) v -= by; if (nav_right) v += 10 * by; if (nav_left) v -= 10 * by; if (v != was) { se(SE_CURSOR); dirty = true; }
        if (pressed.b) { se(SE_BACK); return; } if (pressed.a) { se(SE_OK); vars[id] = MAX(-999999, MIN(999999, v)); must_refresh = true; return; }
    }
}
/* The picture's size, for each television, and what C down does: the cartridge keeps them. */
static void menu_settings(void) {
    extern bool c_fires, mono; extern const char *stamp;
    extern int picture_side(void), picture_top(void); extern void picture_size(int sides, int tops); int at = 0; dirty = true;
    while (true) {
        if (turn()) {
            ui_begin(); ui_window(0, 0, SW, 32); text(8, 10, 1, "SETTINGS"); ui_right(312, 10, 0, stamp); ui_window(0, 32, SW, 208); static const char *w[4] = {"Black at each side", "Black above and below", "C down", "Audio"}; char t[12];
            for (int i = 0; i < 4; i++) { int y = 42 + 16 * i; if (i == at) ui_cursor(4, y - 2, 312, 16, beat); ui_text(8, y, 0, w[i]); snprintf(t, 12, "%d", i ? picture_top() : picture_side()); ui_right(312, y, 0, i < 2 ? t : i == 3 ? mono ? "Mono" : "Stereo" : c_fires ? "is A in auto-fire" : "turns auto-fire on and off"); }
            text(8, 122, 3, "Left and right change it");
        }
        at = step(at, 4, 1); if (pressed.b || pressed.start) { se(SE_BACK); return; }
        int way = nav_right ? 1 : nav_left ? -1 : 0; if (way) { if (at == 2) c_fires = !c_fires; if (at == 3) mono = !mono; picture_size(at ? 0 : way, at == 1 ? way : 0); se(SE_CURSOR); dirty = true; }
    }
}
/* What START opens in a release, wherever the game is: many have no menu of their own. */
void menu_start(void) { extern void talk_again(void); se(SE_OK); menu_settings(); ui_begin(); talk_again(); pressed = (joypad_buttons_t){0}; }
void menu_debug(void) {
    extern void warp(int id); extern const char *stamp; int at = 0, size; if (!names) names = load("debug.bin", 0, &size); if (!names) return;
    static uint16_t *ids; static int n_ids; if (!ids) { uint32_t *d = load("doors.bin", 0, &size); int all = d[0]; ids = malloc(2 * all); for (int i = 0; i < all; i++) { int id = ((uint16_t *)(d + 1))[3 * i]; if (id != game->debug[0]) ids[n_ids++] = id; } free(d); }   /* the debug room is entered from the title only: it wants a new game */
    enum { MENU, SETTINGS, SAVE, MAPS, SWITCHES, VARS, GHOST, FIRE, SPEED, FAST, CALM, SAFE, FOES, HEAL, RICH, LEVEL, N, ROWS = 12 }; int top = 0; dirty = true; se(SE_OK);
    while (true) {
        if (turn()) {
            const char *w[N] = {"Open the menu", "Settings", "Save", "Go to a map", "Switches", "Variables", "Walk through walls", "Auto-fire A", "Hero's speed", "Game's speed", "Fights at random", "Invincible", "Enemies' HP", "Heal everybody", "1000 more money", "A level more"};
            ui_begin(); ui_window(0, 0, SW, 32); text(8, 10, 1, "DEBUG"); ui_right(312, 10, 0, stamp); ui_window(0, 32, SW, 208);
            for (int i = top; i < N && i < top + ROWS; i++) { int y = 42 + 16 * (i - top); if (i == at) ui_cursor(4, y - 2, 312, 16, beat); ui_text(8, y, 0, w[i]); }
#define SEEN(k) if ((k) >= top && (k) < top + ROWS)
#define AT_(k) 312, 42 + 16 * ((k) - top)
            SEEN(FIRE) ui_right(AT_(FIRE), dbg_fire ? 2 : 3, dbg_fire ? "ON" : "OFF"); SEEN(GHOST) ui_right(AT_(GHOST), dbg_ghost ? 2 : 3, dbg_ghost ? "ON" : "OFF"); SEEN(SAFE) ui_right(AT_(SAFE), dbg_safe ? 2 : 3, dbg_safe ? "ON" : "OFF"); SEEN(FOES) ui_right(AT_(FOES), dbg_foes_hp ? 2 : 3, dbg_foes_hp ? "ON" : "OFF"); SEEN(CALM) ui_right(AT_(CALM), dbg_calm ? 3 : 2, dbg_calm ? "OFF" : "ON");
            SEEN(SPEED) { if (dbg_speed) ui_num(AT_(SPEED), 2, dbg_speed); else ui_right(AT_(SPEED), 3, "the game's"); } char t[8]; snprintf(t, 8, "x%d", dbg_fast); SEEN(FAST) ui_right(AT_(FAST), dbg_fast > 1 ? 2 : 3, t); SEEN(RICH) ui_num(AT_(RICH), 0, gold); SEEN(LEVEL) if (n_party) ui_num(AT_(LEVEL), 0, men[party[0]].level);
#undef SEEN
#undef AT_
        }
        if (pressed.c_up || pressed.c_down) { extern int said_for; said_for = 0; dirty = true; }   /* it is in the list */
        at = step(at, N, 1); { int was = top; top = at < top ? at : at >= top + ROWS ? at - ROWS + 1 : top; if (top != was) dirty = true; } if (pressed.b || pressed.start) { se(SE_BACK); break; }
        int way = nav_right ? 1 : nav_left ? -1 : 0; if (at == SPEED && (way || pressed.a)) { dbg_speed = (dbg_speed + (way ? way : 1) + 7) % 7; if (!dbg_speed) hero.speed = 4; se(SE_CURSOR); dirty = true; continue; }
        if (at == FAST && (way || pressed.a)) { dbg_fast = (dbg_fast - 1 + (way ? way : 1) + 4) % 4 + 1; se(SE_CURSOR); dirty = true; continue; }
        if (!pressed.a) continue; se(SE_OK); int k = 0; dirty = true;
        /* Wherever the game is, even where it lets nobody do so. */
        if (at == MENU) { ui_begin(); pressed = (joypad_buttons_t){0}; if (!in_menu) menu_main(); return; }
        if (at == SETTINGS) { menu_settings(); dirty = true; continue; }
        if (at == SAVE) { menu_save(); dirty = true; continue; }
        if (at == MAPS) { for (int i = 0; i < n_ids; i++) if (ids[i] == map->id) k = i; if ((k = long_list(D_MAPS, ids, n_ids, k, "Go to a map")) >= 0) { ui_begin(); pressed = (joypad_buttons_t){0}; leave_menu = true; warp(ids[k]); return; } }
        if (at == SWITCHES) while ((k = long_list(D_SWITCHES, NULL, names_n(D_SWITCHES) - 1, k, "Switches")) >= 0) { switches[k + 1] ^= 1; must_refresh = true; }
        if (at == VARS) while ((k = long_list(D_VARS, NULL, names_n(D_VARS) - 1, k, "Variables")) >= 0) change_var(k + 1);
        if (at == GHOST) dbg_ghost = !dbg_ghost; if (at == FIRE) dbg_fire = !dbg_fire; if (at == CALM) dbg_calm = !dbg_calm; if (at == SAFE) dbg_safe = !dbg_safe; if (at == FOES) dbg_foes_hp = !dbg_foes_hp; if (at == RICH) gold = MIN(999999, gold + 1000);
        if (at == HEAL) for (int i = 0; i < n_party; i++) man_heal(&men[party[i]]); if (at == LEVEL) for (int i = 0; i < n_party; i++) { man_level(&men[party[i]], men[party[i]].level + 1); man_heal(&men[party[i]]); }
        dirty = true;
    }
    ui_begin(); pressed = (joypad_buttons_t){0};
}
