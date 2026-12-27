/* The party: levels, what they wear, what they know, and what an item or a
 * skill does to them. RM2k's rules. */
#include "db.h"
const dbhead_t *db; man_t men[64];
const char *word(int k) { return STR(((const uint32_t *)AT(db, db->t[7].at))[k]); }
#define BIT(m, i) ((m)[(i) >> 3] >> ((i) & 7) & 1)
bool man_knows(const man_t *m, int s) { return s > 0 && s < 416 && BIT(m->skills, s); }
void man_learn(man_t *m, int s, bool yes) { if (s <= 0 || s >= 416) return; if (yes) m->skills[s >> 3] |= 1 << (s & 7); else m->skills[s >> 3] &= ~(1 << (s & 7)); }
#define OF_2003 (game && game->newer == 2)            /* the people are made before the game is opened */
#define TOP_EXP (OF_2003 ? 9999999 : 999999)
int man_exp_for(int id, int level) {
    const person_t *p = PERSON(id); double base = p->exp_base, more = 1.5 + p->exp_more * .01; int sum = 0;
    for (int i = level - 1; i >= 1; i--) { sum += (int)(p->exp_plus + base); base *= more; more = (level * .002 + .8) * (more - 1) + 1; }
    return MIN(sum, TOP_EXP);
}
int man_base(const man_t *m, int k) { int id = m - men; const person_t *p = PERSON(id); if (!p->stats) return 1; return ((const uint16_t *)AT(db, p->stats))[k * p->top + MAX(1, m->level) - 1] + m->mod[k]; }
int man_stat(const man_t *m, int k) {
    int v = man_base(m, k); if (k < ATK) return MAX(k == HP, MIN(k == HP && OF_2003 ? 9999 : 999, v));
    for (int i = 0; i < 5; i++) if (m->equip[i]) { const item_t *t = ITEM(m->equip[i]); v += k == ATK ? t->atk : k == DEF ? t->def : k == SPI ? t->spi : t->agi; }
    v = MAX(1, MIN(999, v)); int half = 0, twice = 0; for (int s = 1; s < STATES; s++) if (m->states >> (s - 1) & 1) { const state_t *t = STATE(s); if (t->flags >> (k - ATK) & 1) { if (t->how == 0) half = 1; if (t->how == 1) twice = 1; } }
    return MAX(1, MIN(999, half && !twice ? v / 2 : twice && !half ? v * 2 : v));
}
static void learn_up_to(man_t *m, int from) { const person_t *p = PERSON(m - men); const uint16_t *s = AT(db, p->skills); for (int i = 0; i < p->n_skills; i++) if (s[2 * i] > from && s[2 * i] <= m->level) man_learn(m, s[2 * i + 1], true); }
void man_level(man_t *m, int level) {
    int id = m - men, was = m->level, top = MAX(1, PERSON(id)->top); m->level = MAX(1, MIN(top, level)); learn_up_to(m, was);
    if (m->level > was) m->exp = MAX(m->exp, man_exp_for(id, m->level)); else if (m->level < was) m->exp = man_exp_for(id, m->level);
    m->hp = MIN(m->hp, man_stat(m, HP)); m->sp = MIN(m->sp, man_stat(m, SP));
}
int man_gain(man_t *m, int by) { int id = m - men, was = m->level, top = PERSON(id)->top; m->exp = MAX(0, MIN(TOP_EXP, m->exp + by)); int l = m->level; while (l < top && m->exp >= man_exp_for(id, l + 1)) l++; while (l > 1 && m->exp < man_exp_for(id, l)) l--; if (l != was) { int e = m->exp; man_level(m, l); m->exp = e; } return l - was; }
void man_heal(man_t *m) { m->states = 0; m->hp = man_stat(m, HP); m->sp = man_stat(m, SP); }
void party_start(void) {
    memset(men, 0, sizeof men);
    for (int i = 1; i < (int)db->t[5].n && i < 64; i++) {
        const person_t *p = PERSON(i); man_t *m = &men[i]; snprintf(m->name, 14, "%s", STR(p->name)); snprintf(m->title, 14, "%s", STR(p->title)); m->sheet = p->sheet; m->sheet_index = p->index; m->face = p->face; m->face_index = p->face_index;
        m->level = 0; memcpy(m->equip, p->equip, sizeof m->equip); int l = MAX(1, p->level); m->level = l; learn_up_to(m, 0); m->exp = man_exp_for(i, l); man_heal(m);
    }
}
void item_add(int id, int n) { if (id > 0 && id < 1000) items[id] = MAX(0, MIN(99, items[id] + n)); must_refresh = true; }
int worn_count(int item) { int n = 0; for (int i = 0; i < n_party; i++) for (int k = 0; k < 5; k++) n += men[party[i]].equip[k] == item; return n; }
bool man_can_wear(int id, int item) { return ITEM(item)->actors >> (id - 1) & 1; }
void man_wear(man_t *m, int slot, int item) {
    if (m->equip[slot]) item_add(m->equip[slot], 1); m->equip[slot] = item; if (item) item_add(item, -1);
    if (slot == 0 && item && ITEM(item)->flags & I_TWO_HANDS && m->equip[1]) { item_add(m->equip[1], 1); m->equip[1] = 0; }
    if (slot == 1 && item && m->equip[0] && ITEM(m->equip[0])->flags & I_TWO_HANDS) { item_add(m->equip[0], 1); m->equip[0] = 0; }
    m->hp = MIN(m->hp, man_stat(m, HP)); m->sp = MIN(m->sp, man_stat(m, SP));
}
int man_weapon_flag(const man_t *m, uint32_t f) { for (int i = 0; i < 5; i++) if (m->equip[i] && ITEM(m->equip[i])->flags & f) return 1; return 0; }
void man_state(man_t *m, int s, bool on) {
    if (s < 1 || s >= STATES) return;
    if (on) { if (s == 1) { m->hp = 0; m->states = 1; } else if (!(m->states & 1)) m->states |= 1ull << (s - 1); } else { if (s == 1 && m->states & 1 && m->hp <= 0) m->hp = 1; m->states &= ~(1ull << (s - 1)); }
}
void man_hp(man_t *m, int by, bool may_die) { if (m->states & 1) return; m->hp = MIN(man_stat(m, HP), m->hp + by); if (m->hp <= 0) { if (may_die) man_state(m, 1, true); else m->hp = 1; } }
void man_sp(man_t *m, int by) { m->sp = MAX(0, MIN(man_stat(m, SP), m->sp + by)); }
int man_shown_state(states_t st) { int best = 0; for (int s = 1; s < STATES; s++) if (st >> (s - 1) & 1 && (!best || STATE(s)->priority >= STATE(best)->priority)) { best = s; if (s == 1) return 1; } return best; }
int skill_cost(const man_t *m, int id) { int c = SKILL(id)->cost; return man_weapon_flag(m, I_HALF_SP) ? (c + 1) / 2 : c; }
/* Silence, and the like: what is of the body, or of the mind, from some point on. */
bool states_ban(states_t st, const skill_t *s) { for (int k = 1; k < STATES; k++) if (st >> (k - 1) & 1) { const state_t *t = STATE(k); if ((t->bans & 1 && s->phys >= t->skill_level) || (t->bans & 2 && s->mag >= t->magic_level)) return true; } return false; }
bool skill_usable(const man_t *m, int id, bool fight) {
    const skill_t *s = SKILL(id); if (m->sp < skill_cost(m, id) || m->states & 1) return false;
    if (states_ban(m->states, s)) return false;
    /* One with a body's attribute, a sword's, a bullet's, asks for a weapon that has it. */
    if (!(s->flags & S_ATTR)) for (int k = 1; k < 32; k++) if (s->attrs >> (k - 1) & 1 && !ATTR(k)->magic) { bool has = false; for (int i = 0; i < 5; i++) if (m->equip[i] && ITEM(m->equip[i])->type == IT_WEAPON) has |= ITEM(m->equip[i])->attrs >> (k - 1) & 1; if (!has) return false; }
    if (s->type == 3) return s->flags & (fight ? S_FIGHT : S_FIELD);
    if (s->type) return !fight && s->type != 0 && false;
    if (fight) return true;
    /* Out of a fight one that only cures wants a state that goes on there, and is not for oneself. */
    if (s->flags & (S_HP | S_SP)) return s->scope >= TO_SELF; if (s->scope <= TO_SELF) return false;
    for (int k = 1; k < STATES; k++) if (s->states >> (k - 1) & 1 && STATE(k)->stays) return true; return false;
}
bool item_usable(int id, bool fight) {
    const item_t *t = ITEM(id); if (!items[id]) return false;
    switch (t->type) {
    case IT_MEDICINE: return !fight || !(t->flags & I_FIELD1);
    case IT_BOOK: case IT_MATERIAL: return !fight;
    case IT_SPECIAL: { const skill_t *s = SKILL(t->skill); return fight ? s->type == 0 || (s->type == 3 && s->flags & S_FIGHT) : (s->type == 3 && s->flags & S_FIELD) || (!s->type && s->scope >= TO_SELF); }
    case IT_SWITCH: return t->flags & (fight ? I_BATTLE : I_FIELD2); }
    return false;
}
static bool cure(man_t *m, states_t states) { bool any = false; for (int s = 1; s < STATES; s++) if (states >> (s - 1) & 1 && m->states >> (s - 1) & 1) { man_state(m, s, false); any = true; } return any; }
bool skill_use(man_t *by, int id, man_t *m) {        /* out of battle */
    const skill_t *s = SKILL(id); int e = s->power + s->phys * man_stat(by, ATK) / 20 + s->mag * man_stat(by, SPI) / 40; bool any = false;
    if (s->vary) { int a = MAX(1, s->vary * e / 10); e += rand() % (a + 1) - a / 2; } e = MAX(0, e);
    bool dead = m->states & 1; if (!(s->flags & S_CURES)) any |= cure(m, s->states);
    if (m->states & 1) return any;
    if (dead) { man_hp(m, (s->flags & S_HP ? e : man_stat(m, HP) * e / 100) - 1, false); return true; }   /* brought back with what it heals, or that much of a hundred */
    if (s->flags & S_HP && m->hp < man_stat(m, HP)) { man_hp(m, e, false); any = true; } if (s->flags & S_SP && m->sp < man_stat(m, SP)) { man_sp(m, e); any = true; } return any;
}
bool item_use(int id, man_t *m) {
    const item_t *t = ITEM(id); bool any = false; int who_ = m - men; if (!man_can_wear(who_, id) && t->type != IT_SPECIAL) return false;
    switch (t->type) {
    case IT_MEDICINE: { if (t->flags & I_KO && !(m->states & 1)) return false; bool dead = m->states & 1; any = cure(m, t->states); if (m->states & 1) return any; int h = t->hp + man_stat(m, HP) * t->hp_rate / 100 - dead, s = t->sp + man_stat(m, SP) * t->sp_rate / 100; if (h > 0 && m->hp < man_stat(m, HP)) { man_hp(m, h, false); any = true; } if (s && m->sp < man_stat(m, SP)) { man_sp(m, s); any = true; } return any; }
    case IT_BOOK: if (man_knows(m, t->skill)) return false; man_learn(m, t->skill, true); return true;
    case IT_MATERIAL: { int up[4] = {t->up[0], t->up[1], t->up[2], t->up[3]}; m->mod[HP] += t->hp_max; m->mod[SP] += t->sp_max; m->mod[ATK] += up[0]; m->mod[DEF] += up[1]; m->mod[SPI] += up[2]; m->mod[AGI] += up[3]; return t->hp_max || t->sp_max || up[0] || up[1] || up[2] || up[3]; }
    case IT_SPECIAL: return skill_use(m, t->skill, m); }
    return any;
}
