/* RM2k's battles: the enemies in front, and what happens told in lines. */
#include "db.h"
#include <stdarg.h>
#include <math.h>
#include <malloc.h>
typedef struct { uint16_t flags, sw_a, sw_b, var; int32_t value; uint16_t turn_a, turn_b, tired_min, tired_max, enemy, e_min, e_max, actor, a_min, a_max; uint32_t cmds, n; uint16_t foe_who, foe_a, foe_b, us_who, us_a, us_b, order_who, order; } PK when_t;
typedef struct { uint16_t enemy, x, y; uint8_t hidden, p; } PK member_t; typedef struct { uint32_t name, members, pages; uint16_t n_members, n_pages; } PK troop_t;
typedef struct { const enemy_t *e; man_t *m; int id, x, y, hp, sp; states_t states; uint8_t held[64]; int mod[6]; int8_t resist[32]; bool here, charged, guard; int blink, dying, burst; double flash; int flash_time, rgb[3]; image_t *img; int act, arg, target; bool ally; int order, told, turns, gauge; bool waits; } fighter_t;   /* `told`: the command of RPG Maker 2003's list that they were given */
#define MOST (game->newer == 2 ? 9999 : 999)          /* that a blow takes */
enum { A_NONE, A_ATTACK, A_DUAL, A_SKILL, A_ITEM, A_GUARD, A_WATCH, A_CHARGE, A_BLAST, A_FLEE, A_CHANGE, A_SPECIAL };
static fighter_t foe[8], us[4]; static int n_foe, turn_, flee_chance, back_n, playing, play_frame; static image_t *back; static troop_t *troop; static uint8_t *page_done; static bool over_, fled_, first_; static int troop_id; bool fighting; interp_t fight_run;
static bool alive(const fighter_t *f) { return f->here && (f->m ? !(f->m->states & 1) : f->hp > 0 && !(f->states & 1)); }
static states_t *states_of(fighter_t *f) { return f->m ? &f->m->states : &f->states; }
static const char *name_of(const fighter_t *f) { return f->m ? f->m->name : STR(f->e->name); }
static int top_of(const fighter_t *f, int k) { return f->m ? man_stat(f->m, k) : k == HP ? f->e->hp : f->e->sp; }
static int stat_of(fighter_t *f, int k) {
    int v = f->m ? man_stat(f->m, k) : k == ATK ? f->e->atk : k == DEF ? f->e->def : k == SPI ? f->e->spi : f->e->agi;
    if (!f->m) { int half = 0, twice = 0; for (int s = 1; s < STATES; s++) if (f->states >> (s - 1) & 1) { const state_t *t = STATE(s); if (t->flags >> (k - ATK) & 1) { half |= t->how == 0; twice |= t->how == 1; } } if (half && !twice) v /= 2; if (twice && !half) v *= 2; }
    return MAX(1, MIN(999, v + f->mod[k]));
}
static int stops(fighter_t *f) { states_t st = *states_of(f); int r = 0; for (int s = 1; s < STATES; s++) if (st >> (s - 1) & 1) { int k = STATE(s)->stops; if (k == 1) return 1; if (k > r) r = k; } return r; }
static void f_hp(fighter_t *f, int by) { if (f->m) { man_hp(f->m, by, true); return; } f->hp = MAX(0, MIN(f->e->hp, f->hp + by)); if (!f->hp) f->states = 1; }

/* --- what is seen --- */
static char line[4][60]; static int lines, mode, cur_, cur2, top2, beat; static bool dirty; static int actor_;
static int opts[4], n_opts, list[416], n_list;
int asking;                                          /* what the fight waits for the player to say, if anything: the tests look */
static void frame(void); static void pause_(int n); static void think(fighter_t *f); static bool done(void); static int step(int at, int n, int cols); static bool hurried;
static fighter_t *acted;
#include "gauge.h"
/* Who an animation is on. */
static fighter_t *struck[8]; static int n_struck; extern bool anim_only_heard;
void fight_struck(int r, int g, int b, int power) { for (int i = 0; i < n_struck; i++) { fighter_t *f = struck[i]; f->rgb[0] = r; f->rgb[1] = g; f->rgb[2] = b; f->flash = power; f->flash_time = 12; } }
static void fighter_draw(void) {
    rdpq_clear(RGBA32(0, 0, 0, 255)); int sx = shake_time ? shake_x : 0;
    if (back) { rdpq_set_mode_copy(false); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(tint_pal(back, tone.r, tone.g, tone.b, tone.s, false), 0, 256); surface_t s = surface_make(back->pix, FMT_CI8, back->w, back->h, back->stride); rdpq_tex_blit(&s, sx, 0, NULL); }
    for (int i = 0; i < n_foe; i++) {
        fighter_t *f = &foe[i]; if (!f->img || !(alive(f) || f->dying || f->burst) || f->blink % 10 >= 5) continue; int a = f->dying ? 7 * f->dying : f->burst ? 12 * f->burst : 255; if (f->e->faint) a = a * 160 / 255; float z = f->burst ? 1 + (20 - f->burst) / 20.f : 1;
        uint16_t *lut = tint_pal(f->img, tone.r, tone.g, tone.b, tone.s, true); if (f->flash > 0) { int w = MIN(31, (int)f->flash); for (int k = 1; k < 256; k++) { int v = lut[k], R = v >> 11, G = v >> 6 & 31, B = v >> 1 & 31; lut[k] = (R + (f->rgb[0] - R) * w / 31) << 11 | (G + (f->rgb[1] - G) * w / 31) << 6 | (B + (f->rgb[2] - B) * w / 31) << 1 | 1; } }
        rdpq_set_mode_standard(); rdpq_mode_tlut(TLUT_RGBA16); rdpq_mode_alphacompare(1); if (a < 255) { rdpq_set_fog_color(RGBA32(0, 0, 0, a)); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY_CONST); }
        rdpq_tex_upload_tlut(lut, 0, 256); surface_t s = surface_make(f->img->pix, FMT_CI8, f->img->w, f->img->h, f->img->stride);
        if (z == 1) rdpq_tex_blit(&s, f->x - f->img->w / 2 + sx, f->y - f->img->h / 2, NULL); else rdpq_tex_blit(&s, f->x, f->y, &(rdpq_blitparms_t){.cx = f->img->w / 2, .cy = f->img->h / 2, .scale_x = z, .scale_y = z});
    }
    if (G) g_draw_party(sx);
    if (playing && !anim_only_heard) { const anim_t *a = anim_get(playing); if (a->screen || !n_struck) anim_draw_at(playing, play_frame / 2, 160, 80); else for (int i = 0; i < n_struck; i++) { fighter_t *f = struck[i]; int h = f->img ? f->img->h / 2 : 24; anim_draw_at(playing, play_frame / 2, f->x, f->y + (a->place == 0 ? -h : a->place == 2 ? h : 0)); } }
    show_pics(0, 0);
    if (flash > 0) { rdpq_set_mode_standard(); rdpq_mode_combiner(RDPQ_COMBINER_FLAT); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY); rdpq_set_prim_color(RGBA32(flash_rgb[0] * 8, flash_rgb[1] * 8, flash_rgb[2] * 8, MIN(255, (int)(flash * 8)))); rdpq_fill_rectangle(0, 0, SW, SH); }
    if (G) g_draw_status(); if (talking) talk_draw(); else ui_draw(); if (G) g_draw_over(); extern void timer_draw(bool fight); timer_draw(true);
    if (fade > 0) { rdpq_set_mode_standard(); rdpq_mode_combiner(RDPQ_COMBINER_FLAT); rdpq_mode_blender(RDPQ_BLENDER_MULTIPLY); rdpq_set_prim_color(RGBA32(0, 0, 0, fade)); rdpq_fill_rectangle(0, 0, SW, SH); }
}
static void frame(void) {
    HEAP("fight frame");
    beat++; if (G) { g_tick(); g_bodies(); for (int i = 0; i < n_party; i++) if (us[i].flash_time) { us[i].flash -= us[i].flash / us[i].flash_time; if (!--us[i].flash_time) us[i].flash = 0; } } extern void timer_tick(void); timer_tick(); screen_update(); for (int i = 0; i < n_foe; i++) { fighter_t *f = &foe[i]; if (f->blink) f->blink--; if (f->dying) f->dying--; if (f->burst) f->burst--; if (f->flash_time) { f->flash -= f->flash / f->flash_time; if (!--f->flash_time) f->flash = 0; } }
    if (playing) { if (!(play_frame & 1)) anim_timing(playing, play_frame / 2); if (++play_frame >= anim_get(playing)->n_frames * 2 || (anim_only_heard && play_frame >= 40)) playing = 0; }
    present(fighter_draw);
}
static void log_paint(void) { if (G) return; ui_begin(); ui_window(0, 160, SW, 80); for (int i = 0; i < lines; i++) ui_text(8, 170 + 16 * i, 0, line[i]); }
/* `hurried`, a test: nothing is waited for */
static void pause_(int n) { if (hurried || G) return; while (n-- > 0) { frame(); if (held.a && n > 3) n -= 3; } }
static void log_clear(void) { lines = 0; log_paint(); }
static void say(const char *f, ...) { if (hurried || G) return; va_list a; if (lines == 4) { memmove(line[0], line[1], sizeof line[0] * 3); lines = 3; } va_start(a, f); vsnprintf(line[lines++], sizeof line[0], f, a); va_end(a); log_paint(); }
static void animate_(int id, fighter_t *const *on, int n, bool wait_) {
    if (hurried || id < 1 || !anim_get(id) || !anim_get(id)->n_frames) return;
    n_struck = 0; bool ours = false; for (int i = 0; i < n && n_struck < 8; i++) { ours |= on[i]->m != NULL; struck[n_struck++] = on[i]; }
    ours &= !G; anim_only_heard = ours; if (ours) n_struck = 0; playing = id; play_frame = 0; if (!wait_) return; while (playing) frame(); anim_only_heard = false; n_struck = 0;
}
static void animate(int id, fighter_t *const *on, int n) { animate_(id, on, n, true); }

/* --- what is done --- */
static int attr_rate(fighter_t *f, int k) { int r = (f->m ? PERSON(f->m - men)->attrs : f->e->attrs)[k - 1]; if (f->m) for (int i = 1; i < 5; i++) if (f->m->equip[i] && ITEM(f->m->equip[i])->attrs >> (k - 1) & 1) r++; r = MAX(0, MIN(4, r + f->resist[k - 1])); const attr_t *a = ATTR(k); return r == 0 ? a->a : r == 1 ? a->b : r == 2 ? a->c : r == 3 ? a->d : a->e; }
static int with_attrs(int v, fighter_t *to, uint32_t attrs) { int phys = -9999, mag = -9999; for (int k = 1; k < 32; k++) if (attrs >> (k - 1) & 1 && k < (int)db->t[3].n) { int r = attr_rate(to, k); if (ATTR(k)->magic) mag = MAX(mag, r); else phys = MAX(phys, r); } if (phys > -9999) v = v * phys / 100; if (mag > -9999) v = v * mag / 100; return v; }
static int state_rate(fighter_t *f, int s) { int r = (f->m ? PERSON(f->m - men)->states : f->e->states)[s - 1]; const state_t *t = STATE(s); int p = r == 0 ? t->a : r == 1 ? t->b : r == 2 ? t->c : r == 3 ? t->d : t->e; if (f->m) for (int i = 1; i < 5; i++) if (f->m->equip[i] && ITEM(f->m->equip[i])->states >> (s - 1) & 1) p = p * (100 - ITEM(f->m->equip[i])->state_chance) / 100; return p; }
static int vary(int v, int by) { if (by > 0 && v > 0) { int a = MAX(1, by * v / 10); return v + rand() % (a + 1) - a / 2; } return v; }
static bool luck(int p) { return rand() % 100 < p; }
static void falls(fighter_t *f) { if (f->m) { g_pose(f, P_DEAD, L_WAIT); say("%s%s", name_of(f), STR(STATE(1)->on_actor)); } else { se(SE_ENEMY_DIES); f->dying = 35; say("%s%s", name_of(f), STR(STATE(1)->on_enemy)); } pause_(30); }
static void infect(fighter_t *f, int s) { states_t *st = states_of(f); if (*st >> (s - 1) & 1) { if (STR(STATE(s)->already)[0]) { say("%s%s", name_of(f), STR(STATE(s)->already)); pause_(30); } return; } if (s == 1) { f_hp(f, -9999); falls(f); return; } if (f->m) man_state(f->m, s, true); else *st |= 1ull << (s - 1); f->held[s] = 0; const char *t = STR(f->m ? STATE(s)->on_actor : STATE(s)->on_enemy); if (t[0]) { say("%s%s", name_of(f), t); pause_(30); } }
/* `body`: of a hundred, how much of a blow it is; it is what wakes somebody up. */
static void hurt(fighter_t *f, int by, int body) {
#ifdef PLAY
    extern volatile int play_tough; if (play_tough && by > 0) by = f->m ? 1 : by * 4;
#endif
    if (G) { g_number(f, MAX(0, by), false); if (by <= 0) { se(f->m ? SE_HURT : SE_ENEMY_HURT); return; } if (f->m) g_pose(f, P_HURT, L_BACK); }
    if (by <= 0) { say("%s%s", name_of(f), word(f->m ? T_ACTOR_UNDAMAGED : T_ENEMY_UNDAMAGED)); se(SE_DODGE); pause_(30); return; }
    if (f->m) { se(SE_HURT); if (!G) { shake_power = 3; shake_speed = 5; shake_time = 8; } } else { se(SE_ENEMY_HURT); f->blink = 30; }
    say("%s %d%s", name_of(f), by, word(f->m ? T_ACTOR_DAMAGED : T_ENEMY_DAMAGED)); f_hp(f, -by); states_t *st = states_of(f); if (alive(f)) for (int s = 2; s < STATES; s++) if (*st >> (s - 1) & 1 && luck(STATE(s)->leaves_hit * body / 100)) *st &= ~(1ull << (s - 1));
    pause_(34); if (!alive(f)) falls(f);
}
bool states_ban(states_t st, const skill_t *s);
static bool can_pay(fighter_t *f, int s) { return f->m ? skill_usable(f->m, s, true) : f->sp >= SKILL(s)->cost && !states_ban(f->states, SKILL(s)); }
static fighter_t *some(fighter_t *side, int n) { int k = 0; for (int i = 0; i < n; i++) k += alive(&side[i]); if (!k) return NULL; k = rand() % k; for (int i = 0; i < n; i++) if (alive(&side[i]) && !k--) return &side[i]; return NULL; }
/* Of a hundred, how many reach somebody: a blow's, and a skill's that can be dodged. */
static int aimed(fighter_t *f, fighter_t *t, int aim) {
    if (stops(t) == 1) return 100;
    states_t st = *states_of(f); for (int s = 1; s < STATES; s++) if (st >> (s - 1) & 1) aim = aim * STATE(s)->aim / 100;
    if (f->m && man_weapon_flag(f->m, I_SURE)) return aim;
    aim = 100 - (100 - aim) * (1 + ((float)stat_of(t, AGI) / stat_of(f, AGI) - 1) / 2); return t->m && man_weapon_flag(t->m, I_DODGE) ? aim - 25 : aim;
}
/* The debug menu's Invincible: nothing an enemy does to the party reaches it, as
 * in the SNES port. Poison and what events take are not blows, and count. */
bool dbg_safe, dbg_foes_hp; static bool safe(const fighter_t *f, const fighter_t *t) { return dbg_safe && t->m && !f->m; }
static void attack(fighter_t *f, fighter_t *to) {
    if (f->m) { int cost = 0; for (int k = 0; k < 5; k++) if (f->m->equip[k] && ITEM(f->m->equip[k])->type == IT_WEAPON) cost += ITEM(f->m->equip[k])->sp_cost; if (cost) man_sp(f->m, -(man_weapon_flag(f->m, I_HALF_SP) ? (cost + 1) / 2 : cost)); }
    const item_t *w = f->m && f->m->equip[0] ? ITEM(f->m->equip[0]) : NULL; bool all = f->m && man_weapon_flag(f->m, I_ALL); say("%s%s", name_of(f), word(T_ATTACKING)); if (!f->m && !G) se(SE_ENEMY_HITS); pause_(20);
    int hits = f->act == A_DUAL || (w && w->flags & I_DUAL) ? 2 : 1; if (G && w) hits *= g_move(f, false, f->m->equip[0])->more + 1; bool ours = to && to->m;
    for (int h = 0; h < hits; h++) for (int i = 0; i < (all ? (ours ? n_party : n_foe) : 1); i++) {
        fighter_t *t = all ? &(ours ? us : foe)[i] : to; if (!t || !alive(t)) { if (all) continue; t = some(ours ? us : foe, ours ? n_party : n_foe); if (!t) return; }
        if (f->m) g_strikes(f, t, f->m->equip[0]); if (f->m) animate(w ? w->anim : PERSON(f->m - men)->bare, &t, 1);
        g_settle(f); int aim = f->m ? (w ? w->hit : 90) : f->e->flags & 1 ? 70 : 90; aim = aimed(f, t, aim);
        if (safe(f, t) || !luck(aim)) { se(SE_DODGE); g_misses(t); say("%s%s", name_of(t), word(T_DODGE)); pause_(30); continue; }
        int one = f->m ? PERSON(f->m - men)->crit : f->e->crit, more = 0; for (int k = 0; f->m && k < 5; k++) if (f->m->equip[k]) more = MAX(more, ITEM(f->m->equip[k])->crit); bool crit = ((one && rand() % one == 0) || luck(more)) && !!f->m != !!t->m && !(t->m && man_weapon_flag(t->m, I_NO_CRIT));
        int d = MAX(0, stat_of(f, ATK) / 2 - stat_of(t, DEF) / 4); if (G && f->m) d = 125 * d / 100;   /* everybody is in the front row */
        if (w) d = with_attrs(d, t, w->attrs); if (crit) d *= 3; else if (f->charged) d *= 2; d = vary(d, 4); if (t->guard) d /= t->m && PERSON(t->m - men)->flags & 8 ? 4 : 2; d = MAX(0, MIN(MOST, d));
        if (crit && G) { flash_rgb[0] = flash_rgb[1] = flash_rgb[2] = 28; flash = 20; flash_time = 8; }
        if (crit) { say("%s%s", name_of(f), word(f->m ? T_ACTOR_CRITICAL : T_ENEMY_CRITICAL)); pause_(16); } hurt(t, d, 100);
        if (w && alive(t)) for (int s = 1; s < STATES; s++) if (w->states >> (s - 1) & 1 && luck(w->state_chance)) { if (w->flags & I_CURES) { states_t *st = states_of(t); *st &= ~(1ull << (s - 1)); } else if (luck(state_rate(t, s))) infect(t, s); }
        if (fight_run.on) return;
    }
    f->charged = false;
}
static void heals(fighter_t *t, int by, int k) { if (by <= 0) return; if (k == HP) g_number(t, by, true); if (k == HP) f_hp(t, by); else if (t->m) man_sp(t->m, by); else t->sp = MIN(t->e->sp, t->sp + by); say("%s%s %s %d", name_of(t), word(T_HP_RECOVERY), word(k == HP ? T_HEALTH_POINTS : T_SPIRIT_POINTS), by); pause_(30); }
static void skill_on(fighter_t *f, fighter_t *t, const skill_t *s, bool friendly) {
    bool any = false, dead = !alive(t); int e = s->power + s->phys * stat_of(f, ATK) / 20 + s->mag * stat_of(f, SPI) / 40; if (!friendly && !(s->flags & S_PIERCE)) e -= s->phys * stat_of(t, DEF) / 40 + s->mag * stat_of(t, SPI) / 80; e = MAX(0, e); e = with_attrs(e, t, s->attrs); int aim = s->hit;
    if (friendly) {
        if (s->states && !(s->flags & S_CURES)) for (int k = 1; k < STATES; k++) if (s->states >> (k - 1) & 1 && *states_of(t) >> (k - 1) & 1 && luck(aim)) { if (t->m) man_state(t->m, k, false); else { t->states &= ~(1ull << (k - 1)); if (k == 1) t->hp = 1; } if (STR(STATE(k)->over)[0]) { say("%s%s", name_of(t), STR(STATE(k)->over)); pause_(30); } any = true; }
        if (!alive(t)) return;
        /* Somebody brought back has what the skill gives, or that much of a hundred if it is not one that heals. */
        if (dead) { int v = vary(e, s->vary); if (!(s->flags & S_HP)) v = top_of(t, HP) * v / 100; heals(t, v - 1, HP); } else if (s->flags & S_HP && luck(aim)) { heals(t, vary(e, s->vary), HP); any = true; } if (s->flags & S_SP && luck(aim)) { heals(t, vary(e, s->vary), SP); any = true; }
        for (int k = ATK; k <= AGI; k++) if (s->flags & (S_ATK << (k - ATK)) && luck(aim)) { int v = vary(e, s->vary); t->mod[k] = MIN(top_of(t, HP) ? stat_of(t, k) : 0, t->mod[k] + v); any = true; }
    } else {
        if (safe(f, t)) { se(SE_DODGE); g_misses(t); say("%s%s", name_of(t), word(T_DODGE)); pause_(30); return; }
        if (s->fail == 3) aim = aimed(f, t, aim);
        if (s->flags & S_HP && luck(aim)) { int d = MIN(MOST, vary(e, s->vary)); if (t->guard) d /= 2; if (s->flags & S_ABSORB) d = MIN(d, t->m ? t->m->hp : t->hp); hurt(t, d, s->phys * 10); if (s->flags & S_ABSORB && alive(f)) heals(f, d, HP); any = true; }
        if (alive(t) && s->flags & S_SP && luck(aim)) { int d = MIN(vary(e, s->vary), t->m ? t->m->sp : t->sp); if (t->m) man_sp(t->m, -d); else t->sp -= d; if (d) { say("%s %s -%d", name_of(t), word(T_SPIRIT_POINTS), d); pause_(30); } if (s->flags & S_ABSORB) heals(f, d, SP); any = true; }
        bool missed = !any && s->flags & (S_HP | S_SP);   /* one that was to hurt and did not does nothing else */
        if (alive(t) && !missed) for (int k = ATK; k <= AGI; k++) if (s->flags & (S_ATK << (k - ATK)) && luck(aim)) { t->mod[k] -= MIN(vary(e, s->vary), stat_of(t, k) / 2); any = true; }
        if (alive(t) && !missed) for (int k = 1; k < STATES; k++) if (s->states >> (k - 1) & 1) { if (s->flags & S_CURES) { *states_of(t) &= ~(1ull << (k - 1)); any = true; } else if (luck(aim) && luck(state_rate(t, k))) { infect(t, k); any = true; if (!alive(t)) break; } }
    }
    /* How well they stand an element, a step up or down, and no further than one. */
    if (s->flags & S_ATTR && alive(t) && (friendly || any || !(s->flags & (S_HP | S_SP)))) for (int k = 1; k < 32; k++) if (s->attrs >> (k - 1) & 1) { int8_t *q = &t->resist[k - 1]; int to = *q + (friendly ? 1 : -1); if (to >= -1 && to <= 1 && luck(aim)) { *q = to; any = true; const char *w = word(friendly ? T_RESISTANCE_INCREASE : T_RESISTANCE_DECREASE); say("%s%s%s", name_of(t), STR(ATTR(k)->name), w); pause_(30); } }
    if (!any) { se(SE_DODGE); g_misses(t); say("%s%s", name_of(t), word(s->fail == 3 ? T_DODGE : T_SKILL_FAILURE_A + MIN(2, s->fail))); pause_(30); }
}
static void use_skill(fighter_t *f, int id, fighter_t *to, bool free_) {
    const skill_t *s = SKILL(id); if (!free_) { if (!can_pay(f, id)) return; if (f->m) man_sp(f->m, -skill_cost(f->m, id)); else f->sp -= s->cost; const char *a = STR(s->using1), *b = STR(s->using2); if (a[0]) say("%s%s", name_of(f), a); if (b[0]) say("%s", b); pause_(24); if (G) { g_note(STR(s->name)); g_wait(15, 50); } }
    if (G && f->m && f->act == A_SKILL && s->scope >= TO_SELF) to = to ? to : f; if (G) g_casts(f, to, id);
    if (s->type == 3) { noise_play(s->sound); switches[in_(s->sw, 5001)] = 1; return; }
    bool mine = s->scope >= TO_SELF, party_ = !!f->m == mine; fighter_t *side = party_ ? us : foe; int n = party_ ? n_party : n_foe;
    if (s->scope == TO_ENEMIES || s->scope == TO_PARTY) { fighter_t *on[8] = {0}; int k = 0; for (int i = 0; i < n; i++) if (alive(&side[i])) on[k++] = &side[i]; animate(s->anim, on, k); for (int i = 0; i < n; i++) if (side[i].here && (alive(&side[i]) || (mine && s->states & 1 && side[i].m))) skill_on(f, &side[i], s, mine); }
    else { fighter_t *t = s->scope == TO_SELF ? f : to; if (!t || (!alive(t) && !(mine && s->states & 1))) t = some(side, n); if (!t) return; animate(s->anim, &t, 1); skill_on(f, t, s, mine); }
}
static void act(fighter_t *f) {
    if (!alive(f)) return; int st = stops(f); fighter_t *t = NULL; bool ours = !!f->m;
    if (st == 1) return; if (st == 2) { f->act = A_ATTACK; t = some(ours ? foe : us, ours ? n_foe : n_party); } else if (st == 3) { f->act = A_ATTACK; t = some(ours ? us : foe, ours ? n_party : n_foe); } else t = f->target >= 0 ? &(f->ally == ours ? us : foe)[f->target] : some(ours ? foe : us, ours ? n_foe : n_party);
    log_clear(); if (f->act != A_GUARD) { states_t s_ = *states_of(f); for (int s = 2; s < STATES; s++) if (s_ >> (s - 1) & 1 && STR(STATE(s)->goes_on)[0]) { say("%s%s", name_of(f), STR(STATE(s)->goes_on)); pause_(24); } }
    switch (f->act) {
    case A_ATTACK: case A_DUAL: attack(f, t); break;
    case A_SKILL: use_skill(f, f->arg, t, false); break;
    case A_ITEM: { int id = f->arg; const item_t *i = ITEM(id); if (!items[id] && !worn_count(id)) break; say("%s %s%s", name_of(f), STR(i->name), word(T_USE_ITEM)); if (G) { g_note(STR(i->name)); g_wait(10, 40); g_goes(f, t, g_move(f, false, id)->move); g_pose(f, P_ITEM, L_WAIT); frame(); } se(SE_ITEM); pause_(24); if (i->type == IT_SPECIAL) use_skill(f, i->skill, t, true); else if (i->type == IT_SWITCH) switches[in_(i->sw, 5001)] = 1; else for (int k = 0; k < n_party; k++) if (i->flags & I_PARTY || &us[k] == t) { man_t *m = us[k].m; int h = m->hp, s = m->sp; states_t was = m->states; if (!item_use(id, m)) continue; for (int q = 1; q < STATES; q++) if ((was & ~m->states) >> (q - 1) & 1 && STR(STATE(q)->over)[0]) { say("%s%s", m->name, STR(STATE(q)->over)); pause_(24); } if (m->hp > h) g_number(&us[k], m->hp - h, true); if (m->hp > h && h) { say("%s%s %s %d", m->name, word(T_HP_RECOVERY), word(T_HEALTH_POINTS), m->hp - h); pause_(24); } if (m->sp > s) { say("%s%s %s %d", m->name, word(T_HP_RECOVERY), word(T_SPIRIT_POINTS), m->sp - s); pause_(24); } } if (i->uses && items[id]) item_add(id, -1); break; }
    case A_GUARD: say("%s%s", name_of(f), word(T_DEFENDING)); break;
    case A_WATCH: say("%s%s", name_of(f), word(T_OBSERVING)); break;
    case A_CHARGE: say("%s%s", name_of(f), word(T_FOCUS)); f->charged = true; break;
    case A_BLAST: say("%s%s", name_of(f), word(T_AUTODESTRUCTION)); se(SE_ENEMY_DIES); f->burst = 20; pause_(20); for (int i = 0; i < n_party; i++) if (alive(&us[i]) && !safe(f, &us[i])) hurt(&us[i], vary(MAX(0, stat_of(f, ATK) - stat_of(&us[i], DEF) / 2), 4) / (us[i].guard ? 2 : 1), 100); f->here = false; break;
    case A_SPECIAL: break;                             /* a page of the troop's answers it */
    case A_FLEE: if (ours) { if (luck(flee_chance)) { say("%s", word(T_ESCAPE_SUCCESS)); if (!G) se(SE_ESCAPE); fled_ = true; } else { flee_chance += 10; if (G) { g_note(word(T_ESCAPE_FAILURE)); g_wait(10, 30); } say("%s", word(T_ESCAPE_FAILURE)); } break; }
        say("%s%s", name_of(f), word(T_ENEMY_ESCAPE)); se(SE_ESCAPE); f->dying = 35; f->here = false; break;
    case A_CHANGE: { say("%s%s", name_of(f), word(T_ENEMY_TRANSFORM)); const enemy_t *e = ENEMY(f->arg); int size; rspq_wait(); image_t *i = load("mon%03d.img", e->image, &size); if (i) { free(f->img); f->img = i; } f->e = e; f->hp = MIN(f->hp, e->hp); f->sp = MIN(f->sp, e->sp); break; }
    default: return; }
    pause_(30);
}
static bool turns(int t, int base, int every) { return every ? t >= base && (t - base) % every == 0 : t == base; }
/* RM2k's: of a hundred, two parts of HP and one of SP. */
static int tired(void) { int hp = 0, hps = 0, sp = 0, sps = 0; for (int i = 0; i < n_party; i++) { man_t *m = us[i].m; hp += m->hp; hps += man_stat(m, HP); sp += m->sp; sps += man_stat(m, SP); } return hps ? 100 - (int)lround(100 * ((double)hp / hps * 2 + (double)sp / MAX(1, sps)) / 3) : 0; }
static void think(fighter_t *f) {
    const act_t *a = AT(db, f->e->acts); int n = MIN(64, f->e->n_acts), w[64] = {0}, best = 0, sum = 0; f->act = A_NONE; f->target = -1; f->ally = false; f->guard = false;
    for (int i = 0; i < n; i++) {
        bool ok = true; int p1 = a[i].p1, p2 = a[i].p2, v = 0, c = 0; if (a[i].kind == 1 && !can_pay(f, a[i].skill)) ok = false;
        switch (a[i].when) { case 1: ok &= switches[in_(a[i].sw, 5001)]; break; case 2: ok &= turns(turn_, p2, p1); break; case 3: for (int k = 0; k < n_foe; k++) c += alive(&foe[k]); ok &= c >= p1 && c <= p2; break; case 4: v = f->hp * 100 / MAX(1, f->e->hp); ok &= v >= p1 && v <= p2; break; case 5: v = f->sp * 100 / MAX(1, f->e->sp); ok &= v >= p1 && v <= p2; break; case 6: for (int k = 0; k < n_party; k++) v += us[k].m->level; v /= MAX(1, n_party); ok &= v >= p1 && v <= p2; break; case 7: v = tired(); ok &= v >= p1 && v <= p2; break; }
        if (ok) { w[i] = a[i].rating; best = MAX(best, w[i]); }
    }
    for (int i = 0; i < n; i++) { if (w[i]) w[i] = MAX(0, w[i] - best + 10); sum += w[i]; } if (!sum) return;
    int k = rand() % sum, i = 0; while ((k -= w[i]) >= 0) i++; const act_t *q = &a[i];
    if (q->kind == 0) { static const uint8_t basic[8] = {A_ATTACK, A_DUAL, A_GUARD, A_WATCH, A_CHARGE, A_BLAST, A_FLEE, A_NONE}; f->act = basic[q->basic & 7]; f->guard = f->act == A_GUARD; }
    else if (q->kind == 1) { f->act = A_SKILL; f->arg = q->skill; if (SKILL(q->skill)->scope == TO_ALLY) { fighter_t *t = some(foe, n_foe); f->target = t ? t - foe : 0; f->ally = true; } }
    else { f->act = A_CHANGE; f->arg = q->enemy; }
#ifdef LOG
    debugf("THINK %s: %d %d, the party tired %d\n", STR(f->e->name), f->act, f->arg, tired());
#endif
    if (q->on) switches[in_(q->on, 5001)] = 1; if (q->off) switches[in_(q->off, 5001)] = 0;
}
/* --- the troop's own events --- */
fighter_t *foe_at(int i) { return i >= 0 && i < n_foe ? &foe[i] : NULL; }
image_t *load_back(int n) { int size; return load("back%03d.img", n, &size); }
bool battle_command(interp_t *in, int code, const int32_t *p, int n) {   /* those only a battle has */
#define PP(i) ((i) < n ? p[i] : 0)
#define VV(i) vars[in_((i), 5001)]
    fighter_t *f = foe_at(PP(0));
    switch (code) {
    case 13110: if (f && alive(f)) { int v = PP(2) == 0 ? PP(3) : PP(2) == 1 ? VV(PP(3)) : PP(3) * f->hp / 100; if (PP(1)) v = -v; if (!PP(4) && f->hp + v < 1) v = 1 - f->hp; f_hp(f, v); g_number(f, abs(v), v > 0); if (!alive(f)) { se(SE_ENEMY_DIES); f->dying = 35; } } return true;
    case 13120: if (f) { int v = PP(2) ? VV(PP(3)) : PP(3); f->sp = MAX(0, MIN(f->e->sp, f->sp + (PP(1) ? -v : v))); } return true;
    case 13130: if (f && PP(2) > 0) { if (PP(1)) { f->states &= ~(1ull << (PP(2) - 1)); if (PP(2) == 1 && !f->hp) f->hp = 1; } else if (PP(2) == 1) { f_hp(f, -9999); f->dying = 35; } else f->states |= 1ull << (PP(2) - 1); } return true;
    case 13150: if (f) f->here = true; return true;
    case 13260: { fighter_t *on[8] = {0}; int k = 0; for (int i = 0; i < n_foe; i++) if ((PP(1) < 0 || PP(1) == i) && alive(&foe[i])) on[k++] = &foe[i]; animate_(PP(0), on, k, PP(2)); return true; }   /* one that is not waited for goes on over what follows */
    case 13210: { if (n < 1 || PP(n - 1) < 0) return true; image_t *b = load_back(PP(n - 1)); if (b) { rspq_wait(); free(back); back = b; } return true; }
    case 1006: if (PP(0) == 0) { fled_ = true; if (!G) se(SE_ESCAPE); if (word(T_ESCAPE_SUCCESS)[0]) say("%s", word(T_ESCAPE_SUCCESS)); }
        else { int k = 0; for (int i = 0; i < n_foe; i++) if ((PP(0) == 1 || PP(1) == i) && alive(&foe[i])) { foe[i].here = false; foe[i].dying = 35; k++; } if (k) se(SE_ESCAPE); } return true;
    case 13410: over_ = true; in->on = false; return true;
    }
    return false;
}
bool battle_asks(const int32_t *p, int n) { fighter_t *f; man_t *m; switch (PP(0)) { case 0: return switches[in_(PP(1), 5001)] == (PP(2) == 0); case 1: { int a = VV(PP(1)), b = PP(2) ? VV(PP(3)) : PP(3); switch (PP(4)) { case 0: return a == b; case 1: return a >= b; case 2: return a <= b; case 3: return a > b; case 4: return a < b; default: return a != b; } } case 2: m = &men[PP(1) & 63]; for (int i = 0; i < n_party; i++) if (us[i].m == m) return alive(&us[i]) && stops(&us[i]) != 1; return false; case 3: f = foe_at(PP(1)); return f && alive(f) && stops(f) != 1; case 4: return false; } return false; }
static bool done(void) { bool a = false, b = false; for (int i = 0; i < n_party; i++) a |= alive(&us[i]); for (int i = 0; i < n_foe; i++) b |= alive(&foe[i]); return over_ || fled_ || !a || !b; }
/* A page of the fight may bring somebody to the party, or take them: who was there goes on as they were. */
extern bool back_to_title;
static void party_now(void) {
    static fighter_t was[4]; bool same = true; for (int i = 0; i < 4; i++) same &= i < n_party ? us[i].m == &men[party[i] & 63] : !us[i].m; if (same) return;
    memcpy(was, us, sizeof was); memset(us, 0, sizeof us);
    for (int i = 0; i < n_party; i++) { man_t *m = &men[party[i] & 63]; us[i].m = m; us[i].here = true; us[i].act = A_NONE; for (int k = 0; k < 4; k++) if (was[k].m == m) us[i] = was[k]; }
    if (G) g_party_now(was);
}
/* `acted`: who has just done something: a page may ask what they were told */
static void pages(int asked) {                      /* those that ask for something of these */
    const when_t *w = AT(troop, troop->pages);
    for (int i = 0; i < troop->n_pages && !done(); i++) {
        const when_t *q = &w[i]; if (page_done[i] || !(q->flags & asked)) continue; fighter_t *f;
        if (q->flags & 1 && !switches[in_(q->sw_a, 5001)]) continue; if (q->flags & 2 && !switches[in_(q->sw_b, 5001)]) continue; if (q->flags & 4 && VV(q->var) < q->value) continue; if (q->flags & 8 && !turns(turn_, q->turn_b, q->turn_a)) continue;
        if (q->flags & 128) { f = foe_at(q->foe_who); if (!f || acted != f || !turns(f->turns, q->foe_b, q->foe_a)) continue; }
        if (q->flags & 256 && !(acted && acted->m == &men[q->us_who & 63] && turns(acted->turns, q->us_b, q->us_a))) continue;
        if (q->flags & 512 && !(acted && acted->m == &men[q->order_who & 63] && acted->told == q->order)) continue;
        if (q->flags & 16) { int v = tired(); if (v < q->tired_min || v > q->tired_max) continue; }
        if (q->flags & 32) { f = foe_at(q->enemy); if (!f) continue; int v = 100 * f->hp / MAX(1, f->e->hp); if (v < q->e_min || v > q->e_max) continue; } if (q->flags & 64) { man_t *m = &men[q->actor & 63]; int v = 100 * m->hp / man_stat(m, HP); if (v < q->a_min || v > q->a_max) continue; }
#ifdef LOG
        debugf("PAGE %d turn %d\n", i + 1, turn_);
#endif
        page_done[i] = 1; run_start(&fight_run, troop, AT(troop, q->cmds), q->n, 0, false); log_clear();
        while (fight_run.on) { if (talking) talk_update(); run(&fight_run); party_now(); if (back_to_title) { over_ = true; fight_run.on = false; break; } frame(); } while (talking) { talk_update(); frame(); } log_clear(); party_now();
        i = -1;   /* and what it changed may call one before it */
    }
}
/* --- the player's side --- */
static int step(int at, int n, int cols) { int was = at; if (!n) return 0; if (nav_down && at + cols < n) at += cols; else if (nav_down && cols == 1 && pressed.d_down) at = 0; if (nav_up && at >= cols) at -= cols; else if (nav_up && cols == 1 && pressed.d_up && !was) at = n - 1; if (cols > 1) { if (nav_right && at + 1 < n) at++; if (nav_left && at) at--; } if (at != was) { se(SE_CURSOR); dirty = true; } return at; }
static void party_box(int x, int at) {
    ui_window(x, 160, 244, 80); for (int i = 0; i < n_party; i++) { man_t *m = us[i].m; int y = 170 + 16 * i, X = x + 8; char t[8]; if (i == at) ui_cursor(x + 4, y - 2, 236, 16, beat); ui_text(X, y, 0, m->name); int s = man_shown_state(m->states); ui_text(X + 80, y, s ? STATE(s)->color : 0, s ? STR(STATE(s)->name) : word(T_NORMAL_STATUS)); int hp = man_stat(m, HP), sp = man_stat(m, SP); ui_text(X + 126, y, 1, word(T_HP_SHORT)); snprintf(t, 8, "%3d/", m->hp); ui_text(X + 138, y, !m->hp ? 5 : m->hp <= hp / 4 ? 4 : 0, t); ui_num(X + 180, y, 0, hp); ui_text(X + 192, y, 1, word(T_SP_SHORT)); snprintf(t, 8, "%3d", m->sp); ui_text(X + 204, y, 0, t); (void)sp; }
}
static void small_menu(int x, int w, const char *const *t, int n, int at) { ui_window(x, 160, w, 80); for (int i = 0; i < n; i++) { if (i == at) ui_cursor(x + 4, 168 + 16 * i, w - 8, 16, beat); ui_text(x + 8, 170 + 16 * i, 0, t[i]); } }
static int pick_foe(void) { int l[8], n = 0, at = 0; for (int i = 0; i < n_foe; i++) if (alive(&foe[i])) l[n++] = i; dirty = true; while (true) { if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); ui_window(0, 160, 136, 80); int top = MAX(0, at - 3); for (int i = top; i < n && i < top + 4; i++) { if (i == at) ui_cursor(4, 168 + 16 * (i - top), 128, 16, beat); ui_text(8, 170 + 16 * (i - top), 0, name_of(&foe[l[i]])); if (dbg_foes_hp) ui_num(130, 170 + 16 * (i - top), 0, foe[l[i]].hp); } ui_window(136, 160, 184, 80); } if (beat % 40 == 0 && n) foe[l[at]].blink = 10; frame(); at = step(at, n, 1); if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a && n) { se(SE_OK); return l[at]; } } }
static int pick_us(int at0) { int at = at0; dirty = true; while (true) { if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); party_box(0, at); ui_window(244, 160, 76, 80); } frame(); at = step(at, n_party, 1); if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a) { se(SE_OK); return at; } } }
static int pick_list(int skills, man_t *m) {           /* 1, those of the skill command; 8 and up, a command's own */
    int at = 0, top = 0; n_list = 0; if (skills) { for (int i = 1; i < (int)db->t[1].n && i < 416; i++) if (man_knows(m, i) && (skills == 1 ? SKILL(i)->type < 4 : SKILL(i)->type == skills - 4)) list[n_list++] = i; } else for (int i = 1; i < 1000 && n_list < 416; i++) if (items[i]) list[n_list++] = i; dirty = true;
    while (true) {
        if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); ui_window(0, 0, SW, 32); if (n_list) ui_text(8, 10, 0, STR(skills ? SKILL(list[at])->about : ITEM(list[at])->about)); ui_window(0, 160, SW, 80); for (int i = top * 2; i < n_list && i < top * 2 + 8; i++) { int x = 8 + (i & 1) * 160, y = 170 + (i / 2 - top) * 16, id = list[i], c = (skills ? skill_usable(m, id, true) : item_usable(id, true)) ? 0 : 3; char t[8]; if (i == at) ui_cursor(x - 4, y - 2, 152, 16, beat); ui_text(x, y, c, STR(skills ? SKILL(id)->name : ITEM(id)->name)); snprintf(t, 8, skills ? "-%3d" : ":%3d", skills ? skill_cost(m, id) : items[id]); ui_text(x + 120, y, c, t); } }
        frame(); at = step(at, n_list, 2); int r = at / 2; top = r < top ? r : r > top + 3 ? r - 3 : top; if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a && n_list) { if (skills ? skill_usable(m, list[at], true) : item_usable(list[at], true)) { se(SE_OK); return list[at]; } se(SE_NO); }
    }
}
/* What one of the party will do; false to go back to the one before. */
static bool may_flee;
static bool command(int i) {
    fighter_t *f = &us[i]; man_t *m = f->m; const char *sk = STR(PERSON(m - men)->skill_name); const char *w[8] = {word(T_COMMAND_ATTACK), sk[0] ? sk : word(T_COMMAND_SKILL), word(T_COMMAND_DEFEND), word(T_COMMAND_ITEM)}; int at = 0, n = 4, kind[8] = {O_ATTACK, O_SKILL, O_DEFEND, O_ITEM}, id[8] = {0}; dirty = true;
    if (PERSON(m - men)->commands) { n = 0; for (const order_t *o = AT(db, PERSON(m - men)->commands); o->id && n < 7; o++, n++) { w[n] = o->kind == O_SKILL && sk[0] ? sk : STR(o->name); kind[n] = o->kind; id[n] = o->id; } }
    while (true) {
        if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); party_box(0, i); int top = MAX(0, at - 3); small_menu(244, 76, w + top, MIN(4, n - top), at - top); } frame(); at = step(at, n, 1); if (pressed.b) { se(SE_BACK); return false; } if (!pressed.a) continue; int k, t, o = kind[at];
        if (o == O_ESCAPE && !may_flee) { se(SE_NO); continue; } se(SE_OK); f->guard = false; f->ally = false; f->target = -1; f->told = id[at];
        if (o == O_ATTACK) { if (man_weapon_flag(m, I_ALL)) k = 0; else if ((k = pick_foe()) < 0) { dirty = true; continue; } f->act = A_ATTACK; f->target = k; return true; }
        if (o == O_DEFEND) { f->act = A_GUARD; f->guard = true; return true; }
        if (o == O_SPECIAL) { f->act = A_SPECIAL; return true; } if (o == O_ESCAPE) { f->act = A_FLEE; return true; }
        bool skill = o != O_ITEM; k = pick_list(o == O_ITEM ? 0 : o == O_SKILL ? 1 : o, m); dirty = true; if (k < 0) continue; int scope = skill ? SKILL(k)->type == 3 ? TO_SELF : SKILL(k)->scope : ITEM(k)->type == IT_SPECIAL ? SKILL(ITEM(k)->skill)->scope : ITEM(k)->type == IT_SWITCH ? TO_SELF : ITEM(k)->flags & I_PARTY ? TO_PARTY : TO_ALLY;
        t = scope == TO_ENEMY ? pick_foe() : scope == TO_ALLY ? pick_us(i) : 0; if (t < 0) continue; f->act = skill ? A_SKILL : A_ITEM; f->arg = k; f->target = scope == TO_SELF ? i : t; f->ally = scope >= TO_SELF; return true;
    }
}
/* What RM2k does for somebody who fights by themselves: every skill they can
 * use and a plain blow are worth so much, as EasyRPG has it, bugs and all, and
 * the best is done. The first enemy standing is worth more. */
static bool leads(const fighter_t *t) { for (int i = 0; i < n_foe; i++) if (alive(&foe[i])) return t == &foe[i]; return false; }
static double blow_worth(fighter_t *f, fighter_t *t) {
    if (!alive(t)) return 0; const item_t *w = f->m->equip[0] ? ITEM(f->m->equip[0]) : NULL; int d = MAX(0, stat_of(f, ATK) / 2 - stat_of(t, DEF) / 4); if (w) d = with_attrs(d, t, w->attrs);
    double r = d >= t->hp ? 1.5 : (double)d / t->hp; if (leads(t)) r = r * 1.5 + .5; return r > 0 ? rand() % 100 / 100. + r * 1.5 : 0;
}
static double skill_worth(fighter_t *f, fighter_t *t, const skill_t *s) {
    bool mine = s->scope >= TO_SELF; double cost = (double)s->cost / MAX(1, top_of(f, SP)); if (mine && !alive(t)) return s->states & 1 ? s->power / 1000. + 1 : 0; if (!(s->flags & S_HP) || !alive(t)) return 0;
    int e = s->power + s->phys * stat_of(f, ATK) / 20 + s->mag * stat_of(f, SPI) / 40; if (!mine && !(s->flags & S_PIERCE)) e -= s->phys * stat_of(t, DEF) / 40 + s->mag * stat_of(t, SPI) / 80; e = vary(with_attrs(MAX(0, e), t, s->attrs), s->vary);
    if (mine) { int top = top_of(t, HP); return MAX(0, (double)MIN(e, top - t->m->hp) / top - cost / 8); }
    double r = MAX(0, (e >= t->hp ? 1.5 : (double)e / t->hp) - cost / 4); return leads(t) ? r * 1.5 + .5 : r;
}
static void auto_act(fighter_t *f) {
    f->act = A_ATTACK; f->guard = f->ally = false; f->target = -1; int best = 0; double worth = 0, blow = 0;
    for (int id = 1; id < (int)db->t[1].n && id < 416; id++) {
        const skill_t *s = SKILL(id); if (!man_knows(f->m, id) || s->type || !can_pay(f, id)) continue; bool mine = s->scope >= TO_SELF, each = s->scope == TO_ENEMY || s->scope == TO_ALLY; double v = 0;
        if (s->scope == TO_SELF) v = skill_worth(f, f, s); else for (int i = 0; i < (mine ? n_party : n_foe); i++) { double o = skill_worth(f, &(mine ? us : foe)[i], s); v = each ? MAX(v, o) : v + o; }
        if (v > 0) v += rand() % 100 / 100.; if (v > worth) { worth = v; best = id; }
    }
    for (int i = 0; i < n_foe; i++) blow = MAX(blow, blow_worth(f, &foe[i]));
    const skill_t *s = best && blow < worth ? SKILL(best) : NULL; worth = 0; if (s) { f->act = A_SKILL; f->arg = best; f->ally = s->scope >= TO_SELF; }
    if (s && s->scope == TO_SELF) { f->target = f - us; return; }
    for (int i = 0; i < (s && f->ally ? n_party : n_foe); i++) { double o = s ? skill_worth(f, &(f->ally ? us : foe)[i], s) : blow_worth(f, &foe[i]); if (o > worth) { worth = o; f->target = i; } }
#ifdef LOG
    debugf("AUTO %s: %s on %d, sp %d\n", f->m->name, s ? STR(s->name) : "a blow", f->target, f->m->sp);
#endif
}
static bool orders(bool can_flee) {                  /* the whole party's; false when they try to run */
    may_flee = can_flee; const char *w[3] = {word(T_BATTLE_FIGHT), word(T_BATTLE_AUTO), word(T_BATTLE_ESCAPE)}; int at = 0;
again: dirty = true; asking = 1;
    while (true) { if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); small_menu(0, 76, w, 3, at); party_box(76, -1); } frame(); at = step(at, 3, 1); if (!pressed.a) continue; if (at == 2 && !can_flee) { se(SE_NO); continue; } se(SE_OK); break; }
    if (at == 2) return false;
    for (int i = 0; i < n_party; i++) { us[i].act = A_NONE; us[i].guard = false; us[i].told = 0; }
    if (at == 1) { for (int i = 0; i < n_party; i++) if (alive(&us[i])) auto_act(&us[i]); return true; }
    for (int i = 0; i < n_party;) { fighter_t *f = &us[i]; if (!alive(f) || stops(f) || PERSON(f->m - men)->flags & 4) { if (alive(f)) auto_act(f); i++; continue; } if (command(i)) { i++; continue; } do i--; while (i >= 0 && (!alive(&us[i]) || stops(&us[i]))); if (i < 0) goto again; }
    return true;
}
static int faster(const void *a, const void *b) { return (*(fighter_t *const *)b)->order - (*(fighter_t *const *)a)->order; }
static void wear_off(fighter_t *f) {
    if (!alive(f)) return; states_t *st = states_of(f); int hp = 0, sp = 0;
    for (int s = 2; s < STATES; s++) if (*st >> (s - 1) & 1) { const state_t *t = STATE(s); f->held[s]++; int h = t->hp + top_of(f, HP) * t->hp_max / 100, p = t->sp + top_of(f, SP) * t->sp_max / 100; if (t->hp_kind == 0) hp -= h; else if (t->hp_kind == 1) hp += h; if (t->sp_kind == 0) sp -= p; else if (t->sp_kind == 1) sp += p; if (f->held[s] > t->hold && luck(t->leaves)) { *st &= ~(1ull << (s - 1)); if (STR(t->over)[0]) { log_clear(); say("%s%s", name_of(f), STR(t->over)); pause_(30); } } }
    if (hp) { int now = f->m ? f->m->hp : f->hp; hp = MAX(1 - now, hp); if (hp) { f_hp(f, hp); g_number(f, abs(hp), hp > 0); } } if (sp && f->m) man_sp(f->m, sp);
}
/* RPG Maker 2003 says it a line at a time, above. */
static void g_won(void) {
    int exp = 0, cash = 0; ui_begin(); g_wait(60, 60); for (int i = 0; i < n_party; i++) if (alive(&us[i])) { us[i].guard = false; g_pose(&us[i], P_WON, L_LOOP); } song_play(sys_music[2].n, sys_music[2].volume, sys_music[2].tempo, 0); g_wait(30, 30);
    for (int i = 0; i < n_foe; i++) if (foe[i].hp <= 0) { exp += foe[i].e->exp; cash += foe[i].e->gold; } g_told("%s", word(T_VICTORY)); if (exp) g_told("%d%s", exp, word(T_EXP_RECEIVED));
    if (cash) { g_told("%s %d%s%s", word(T_GOLD_RECIEVED_A), cash, word(T_GOLD), word(T_GOLD_RECIEVED_B)); gold = MIN(999999, gold + cash); }
    for (int i = 0; i < n_foe; i++) if (foe[i].hp <= 0 && foe[i].e->drop && luck(foe[i].e->drop_chance)) { item_add(foe[i].e->drop, 1); g_told("%s%s", STR(ITEM(foe[i].e->drop)->name), word(T_ITEM_RECIEVED)); }
    for (int i = 0; i < n_party; i++) { if (!alive(&us[i])) continue; man_t *m = us[i].m; uint8_t knew[52]; memcpy(knew, m->skills, 52); if (man_gain(m, exp) <= 0) continue; g_told("%s %s %d%s", m->name, word(T_LEVEL), m->level, word(T_LEVEL_UP)); for (int s = 1; s < 416; s++) if (man_knows(m, s) && !(knew[s >> 3] >> (s & 7) & 1)) g_told("%s%s", STR(SKILL(s)->name), word(T_SKILL_LEARNED)); }
}
static void won(void) {
    if (G) { g_won(); return; }
    int exp = 0, cash = 0; song_play(sys_music[2].n, sys_music[2].volume, sys_music[2].tempo, 0); pause_(40); log_clear(); say("%s", word(T_VICTORY)); for (int i = 0; i < n_foe; i++) if (foe[i].hp <= 0) { exp += foe[i].e->exp; cash += foe[i].e->gold; }
    if (exp) say("%d%s", exp, word(T_EXP_RECEIVED)); if (cash) { say("%s %d%s%s", word(T_GOLD_RECIEVED_A), cash, word(T_GOLD), word(T_GOLD_RECIEVED_B)); gold = MIN(999999, gold + cash); }
#ifdef FIGHT
#define KEY() pause_(8)
#else
#define KEY() do frame(); while (!pressed.a && !pressed.b)
#endif
    for (int i = 0; i < n_foe; i++) if (foe[i].hp <= 0 && foe[i].e->drop && luck(foe[i].e->drop_chance)) { item_add(foe[i].e->drop, 1); if (lines == 4) { KEY(); log_clear(); } say("%s%s", STR(ITEM(foe[i].e->drop)->name), word(T_ITEM_RECIEVED)); } KEY();
    for (int i = 0; i < n_party; i++) { if (!alive(&us[i])) continue; man_t *m = us[i].m; uint8_t knew[52]; memcpy(knew, m->skills, 52); if (man_gain(m, exp) <= 0) continue; log_clear(); say("%s %s %d%s", m->name, word(T_LEVEL), m->level, word(T_LEVEL_UP)); for (int s = 1; s < 416; s++) if (man_knows(m, s) && !(knew[s >> 3] >> (s & 7) & 1)) { if (lines == 4) { KEY(); log_clear(); } say("%s%s", STR(SKILL(s)->name), word(T_SKILL_LEARNED)); } KEY(); }
}
#ifdef SKILLS
/* Every skill, forty times on somebody fresh, and every thing that is used: tools/skills.py says whether it is what RM2k's rules give. */
static void fresh(fighter_t *t, bool low, states_t st) { if (t->m) { t->m->states = st; t->m->hp = st & 1 ? 0 : low ? 1 : man_stat(t->m, HP); t->m->sp = low ? 0 : man_stat(t->m, SP); } else { t->states = 0; t->hp = t->e->hp; t->sp = t->e->sp; } memset(t->mod, 0, sizeof t->mod); memset(t->resist, 0, sizeof t->resist); t->guard = t->charged = false; }
#define ENEMY_ID(x) ((int)((x) - ENEMY(0)))
void skills_try(void) {
    hurried = true; fighter_t *f = &us[0], *a = &us[1], *e = &foe[0]; n_foe = 1;
    for (int k = 0; k < 2; k++) { fighter_t *t = k ? a : f; debugf("MAN %d hp %d sp %d atk %d def %d spi %d agi %d\n", (int)(t->m - men), man_stat(t->m, HP), man_stat(t->m, SP), stat_of(t, ATK), stat_of(t, DEF), stat_of(t, SPI), stat_of(t, AGI)); }
    debugf("FOE id %d hp %d sp %d atk %d def %d spi %d agi %d\n", ENEMY_ID(e->e), e->e->hp, e->e->sp, stat_of(e, ATK), stat_of(e, DEF), stat_of(e, SPI), stat_of(e, AGI));
    for (int id = 1; id < (int)db->t[1].n; id++) {
        const skill_t *s = SKILL(id); if (!STR(s->name)[0]) continue; if (s->type) { if (s->type == 3) { switches[s->sw] = 0; fresh(f, false, 0); use_skill(f, id, f, true); debugf("SWITCH %d %d %d\n", id, s->sw, switches[s->sw]); } continue; }
        bool mine = s->scope >= TO_SELF, self = s->scope == TO_SELF; fighter_t *t = self ? f : mine ? a : e; int lo[2] = {99999, 99999}, hi[2] = {-99999, -99999}, hits = 0, drained = 0; int m_lo[4] = {0}, m_hi[4] = {0}; states_t got = 0, cured = 0; int res[32] = {0};
        for (int n = 0; n < 40; n++) {
            states_t st = mine ? (s->states ? s->states & ~(states_t)(self ? 1 : 0) : 0) : 0; if (st & 1) st = 1; fresh(f, true, 0); fresh(a, true, 0); fresh(e, false, 0); fresh(t, mine, st); f->m->sp = 0; if (!self) f->m->hp = 1;
            int h = t->m ? t->m->hp : t->hp, p = t->m ? t->m->sp : t->sp, fh = f->m->hp; use_skill(f, id, t, true); int dh = (t->m ? t->m->hp : t->hp) - h, dp = (t->m ? t->m->sp : t->sp) - p; if (dh) { lo[0] = MIN(lo[0], dh); hi[0] = MAX(hi[0], dh); } if (dp) { lo[1] = MIN(lo[1], dp); hi[1] = MAX(hi[1], dp); } hits += dh || dp; if (!mine) drained = MAX(drained, f->m->hp - fh);
            for (int k = 0; k < 4; k++) { m_lo[k] = MIN(m_lo[k], t->mod[ATK + k]); m_hi[k] = MAX(m_hi[k], t->mod[ATK + k]); } states_t now = *states_of(t); got |= now & ~st; cured |= st & ~now; for (int k = 0; k < 32; k++) if (t->resist[k]) res[k] = t->resist[k];
        }
        uint32_t up = 0, down = 0; for (int k = 0; k < 32; k++) { if (res[k] > 0) up |= 1u << k; if (res[k] < 0) down |= 1u << k; }
        debugf("SKILL %d hits %d hp %d %d sp %d %d mods %d %d %d %d %d %d %d %d", id, hits, lo[0], hi[0], lo[1], hi[1], m_lo[0], m_hi[0], m_lo[1], m_hi[1], m_lo[2], m_hi[2], m_lo[3], m_hi[3]); debugf(" got %016llx cured %016llx up %08lx down %08lx drained %d\n", got, cured, up, down, drained); if (id % 40 == 0) frame();
    }
    for (int id = 1; id < (int)db->t[0].n; id++) {
        const item_t *i = ITEM(id); if (!STR(i->name)[0] || i->type < IT_MEDICINE) { if (i->type != IT_MEDICINE) continue; } man_t *m = f->m; man_t kept = *m; fresh(f, true, i->type == IT_MEDICINE ? i->states : 0); items[id] = 5; if (i->type == IT_SPECIAL) m->sp = 0; int h = m->hp, p = m->sp; states_t st = m->states; bool usable = item_usable(id, false), did = usable && i->type != IT_SWITCH && item_use(id, m), skill = i->type == IT_BOOK && man_knows(m, i->skill);
        debugf("ITEM %d type %d usable %d did %d hp %d sp %d cured %016llx learnt %d mods %d %d %d %d %d %d wears %d\n", id, i->type, usable, did, m->hp - h, m->sp - p, st & ~m->states, skill, m->mod[0] - kept.mod[0], m->mod[1] - kept.mod[1], m->mod[2] - kept.mod[2], m->mod[3] - kept.mod[3], m->mod[4] - kept.mod[4], m->mod[5] - kept.mod[5], man_can_wear(m - men, id)); *m = kept; items[id] = 0;
    }
    /* Every weapon, on the first of them: what it costs, how it hits. */
    for (int id = 1; id < (int)db->t[0].n; id++) { const item_t *i = ITEM(id); if (!STR(i->name)[0] || i->type != IT_WEAPON) continue; man_t *m = f->m, kept = *m; memset(m->equip, 0, sizeof m->equip); m->equip[0] = id; int lo = 99999, hi = 0, hits = 0, cost = 0; states_t got = 0; for (int n = 0; n < 60; n++) { fresh(f, false, 0); fresh(e, false, 0); int p = m->sp; attack(f, e); int d = e->e->hp - e->hp; if (d) { hits++; lo = MIN(lo, d); hi = MAX(hi, d); } cost = p - m->sp; got |= e->states; } debugf("WEAPON %d atk %d hits %d of 60 %d %d cost %d got %016llx\n", id, stat_of(f, ATK), hits, lo, hi, cost, got); *m = kept; if (id % 40 == 0) frame(); }
    debugf("ALL TRIED\n"); hurried = false;
}
#endif
int battle(int id, int where, bool can_flee, bool first) {
    extern int face_sheet; face_sheet = -1;
#ifdef ALIKE
    return WON;                                      /* a picture of each map: nobody is there to fight */
#endif
    int size; troop = load("troop%03d.bin", id, &size); if (!troop || !troop->n_members) { free(troop); missing("troop", id); return WON; }
    troop_id = id; { int n; G = load("gauge.bin", 0, &n); }
    song_aside(); se(SE_BATTLE); if (sys_music[1].n >= 0) song_play(sys_music[1].n, sys_music[1].volume, sys_music[1].tempo, 0);
    extern void fight_leaves_map(void), fight_shows(void (*draw)(void), bool comes); if (!hurried) fight_leaves_map(); extern void screen_rest(void); screen_rest(); anim_sheet(-1);
    memset(foe, 0, sizeof foe); memset(us, 0, sizeof us); n_foe = MIN(8, troop->n_members); const member_t *mb = AT(troop, troop->members); page_done = calloc(troop->n_pages + 1, 1); over_ = fled_ = false; first_ = first; turn_ = 0; playing = 0; lines = 0; fighting = true; fight_run.on = false; int agi_a = 0, agi_b = 0;
    int ground = where < 0 ? terrain_at(hero.x, hero.y) : 0; can_run = can_flee;
    if (where < 0) { where = PLACE(map->id)->back; if (where < 0) where = TERRAIN(terrain_at(hero.x, hero.y))->back; } 
#ifdef LOG
    debugf("BACK %d for troop %d\n", where, id);
#endif
    back = where >= 0 ? load("back%03d.img", where, &size) : NULL;
    for (int i = 0; i < n_foe; i++) { fighter_t *f = &foe[i]; f->e = ENEMY(mb[i].enemy); f->x = mb[i].x; f->y = mb[i].y; f->here = !mb[i].hidden; f->hp = f->e->hp; f->sp = f->e->sp; if (f->e->image >= 0) f->img = load("mon%03d.img", f->e->image, &size); agi_b += f->e->agi; }
    for (int i = 0; i < n_party; i++) { us[i].m = &men[party[i]]; us[i].here = true; agi_a += man_stat(us[i].m, AGI); } flee_chance = MAX(0, MIN(100, 150 - 100 * (agi_b / n_foe) / MAX(1, agi_a / MAX(1, n_party))));
    tone_t was_tone = tone; tone = (tone_t){100, 100, 100, 100, 100, 100, 100, 100, 0}; int was_weather = weather; weather = 0; flash = 0; flash_time = 0; shake_time = 0;
    if (G) { g_start(ground); ui_begin(); } log_clear(); fight_shows(fighter_draw, true); if (G) { if (first && word(T_SPECIAL_COMBAT)[0]) { g_note(word(T_SPECIAL_COMBAT)); g_wait(30, 70); g_note(""); } } else for (int i = 0; i < n_foe; i++) if (foe[i].here) { if (lines == 4) { pause_(30); log_clear(); } say("%s%s", name_of(&foe[i]), word(T_ENCOUNTER)); pause_(12); } if (first) say("%s", word(T_SPECIAL_COMBAT)); pause_(40);
#ifdef SKILLS
    skills_try(); over_ = true;
#endif
    if (!G) pages(~0);
    if (G) g_fight(); else while (!done()) {
#ifdef FIGHT
        for (int i = 0; i < n_party; i++) auto_act(&us[i]); if (turn_ > 6) over_ = true; bool go = true;
#else
        bool go = orders(can_flee);
#endif
        asking = 0; if (!go) { log_clear(); if (first_ || luck(flee_chance)) { say("%s", word(T_ESCAPE_SUCCESS)); se(SE_ESCAPE); pause_(50); fled_ = true; break; } flee_chance += 10; say("%s", word(T_ESCAPE_FAILURE)); pause_(50); for (int i = 0; i < n_party; i++) us[i].act = A_NONE; }
        fighter_t *all[12]; int n = 0; for (int i = 0; i < n_party; i++) if (alive(&us[i])) { fighter_t *f = all[n++] = &us[i]; f->order = stat_of(f, AGI); f->order += rand() % (f->order / 4 + 3); if (f->act == A_GUARD) f->order = 10000; if (f->act == A_ATTACK && man_weapon_flag(f->m, I_FIRST)) f->order += 9999; }
        if (!first_) for (int i = 0; i < n_foe; i++) if (alive(&foe[i])) { fighter_t *f = all[n++] = &foe[i]; think(f); f->order = stat_of(f, AGI); f->order += rand() % (f->order / 4 + 3); if (f->act == A_GUARD) f->order = 10000; } first_ = false;
        qsort(all, n, sizeof *all, faster); for (int i = 0; i < n && !done(); i++) { if (alive(all[i])) all[i]->turns++; act(all[i]); acted = all[i]; if (!done()) pages(~0); acted = NULL; }
        for (int i = 0; i < n && !done(); i++) wear_off(all[i]); turn_++; memset(page_done, 0, troop->n_pages); if (!done()) pages(~0);   /* each page once a turn */
    }
    int left = 0; for (int i = 0; i < n_party; i++) left += alive(&us[i]); int r = fled_ ? FLED : !left ? LOST : WON;
    tally[FIGHTS]++; tally[r == WON ? WINS : r == FLED ? RUNS : LOSSES]++;
    if (r == WON && !over_) won(); else if (r == LOST && G) { ui_begin(); g_wait(60, 60); g_told("%s", word(T_DEFEAT)); } else if (r == FLED && G) g_runs(); else if (r == LOST) { log_clear(); say("%s", word(T_DEFEAT)); pause_(120); }
    for (int i = 0; i < n_party; i++) { man_t *m = us[i].m; for (int s = 2; s < STATES; s++) if (m->states >> (s - 1) & 1 && !STATE(s)->stays) m->states &= ~(1ull << (s - 1)); }
    fight_shows(fighter_draw, false); ui_begin(); rspq_wait(); if (G) g_ends(); for (int i = 0; i < n_foe; i++) free(foe[i].img); free(back); back = NULL; free(troop); free(page_done); anim_sheet(-1); n_foe = 0; fighting = false; tone = was_tone; weather = was_weather; flash = 0; flash_time = 0; talking = false; song_back(); pressed = (joypad_buttons_t){0}; must_refresh = true; return r;
}
/* A step on a map with fights of its own. */
int fight_steps = -1;                                /* a map's steps between fights, when an event changed them; -1, its own */
bool map_fight(void) {
    static int walked, on, seen; const place_t *p = PLACE(map->id); int steps = fight_steps >= 0 ? fight_steps : p->steps; if (on != map->id) { on = map->id; walked = 0; } extern bool dbg_calm, ghosting; if (ghosting || dbg_calm || !n_party) return false; if (steps <= 0) { walked = 0; return false; }
    int ground = terrain_at(hero.x, hero.y); const terrain_t *t = TERRAIN(ground); walked += t->rate;
    static const struct { int ratio; float k; } row[8] = {{0, .0625f}, {20, .125f}, {40, .25f}, {60, .5f}, {100, 2}, {140, 4}, {160, 8}, {180, 16}}; int r = walked / steps; float k = 0; for (int i = 0; i < 8; i++) if (r >= row[i].ratio) k = row[i].k;
    if (rand() / (float)RAND_MAX >= k / steps * t->rate / 100) return false; walked = 0;
    /* Whoever may be here: of the map, and of each area the hero stands on. */
    const fight_t *f = AT(db, p->troops); int n = 0, which = 0; for (int i = 0; i < p->n; i++) if (hero.x >= f[i].left && hero.x < f[i].right && hero.y >= f[i].top && hero.y < f[i].bottom && (f[i].terrains >> ((ground - 1) & 63) & 1) && rand() % ++n == 0) which = f[i].troop;
    if (!n) return false;
#ifdef LOG
    debugf("AT RANDOM troop %d map %d at %d,%d of %d, fight %d\n", which, map->id, hero.x, hero.y, n, ++seen);
#endif
    (void)seen; extern bool back_to_title; if (battle(which, -1, true, rand() % 32 == 0) == LOST) menu_over(); else { extern void fight_back(void); fight_back(); } return true;
}
