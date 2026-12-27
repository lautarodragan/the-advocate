/* The database, as pack_db.py writes it. The two go together. */
#pragma once
#include "rm2k.h"
#include "terms.h"
#define PK __attribute__((packed))
typedef uint64_t states_t;                           /* a bit for each, from the first */
#define STATES 63                                    /* the first that there is no room for */
typedef struct { uint32_t name, about; uint16_t price; uint8_t type, uses; int16_t atk, def, spi, agi, up[4], hp_max, sp_max, hp, hp_rate, sp, sp_rate; uint16_t skill, sw; int16_t anim; uint8_t hit, crit, state_chance, message; uint32_t flags, attrs; uint64_t actors; uint16_t sp_cost, p0; states_t states; } PK item_t;
enum { I_TWO_HANDS = 1, I_DUAL = 2, I_ALL = 4, I_SURE = 8, I_FIRST = 16, I_NO_CRIT = 32, I_DODGE = 64, I_HALF_SP = 128, I_NO_FLOOR = 256, I_CURSED = 512, I_PARTY = 1024, I_KO = 2048, I_BATTLE = 4096, I_FIELD1 = 8192, I_FIELD2 = 16384, I_SKILL = 32768, I_CURES = 65536 };
enum { IT_NORMAL, IT_WEAPON, IT_SHIELD, IT_ARMOR, IT_HELMET, IT_OTHER, IT_MEDICINE, IT_BOOK, IT_MATERIAL, IT_SPECIAL, IT_SWITCH };
typedef struct { uint32_t name, about, using1, using2; uint16_t cost; uint8_t type, scope; int16_t anim; uint8_t phys, mag; int16_t power, hit; uint16_t sw; int16_t sound; uint8_t vary, fail; uint32_t flags, attrs; states_t states; uint16_t volume, p; } PK skill_t;
enum { S_HP = 1, S_SP = 2, S_ATK = 4, S_DEF = 8, S_SPI = 16, S_AGI = 32, S_ABSORB = 64, S_PIERCE = 128, S_ATTR = 256, S_CURES = 512, S_FIELD = 1024, S_FIGHT = 2048 };
enum { TO_ENEMY, TO_ENEMIES, TO_SELF, TO_ALLY, TO_PARTY };
typedef struct { uint32_t name, on_actor, on_enemy, already, goes_on, over; uint8_t color, priority, stops, a, b, c, d, e; int16_t hold, leaves, leaves_hit, hp_max, hp, hp_steps; uint16_t hp_map, aim; int16_t sp_max, sp, sp_steps, sp_map; uint8_t stays, flags, how, bans, skill_level, magic_level, hp_kind, sp_kind; } PK state_t;
typedef struct { uint32_t name; uint8_t magic, p; int16_t a, b, c, d, e; } PK attr_t;
typedef struct { uint8_t kind, basic, when, rating; uint16_t skill, enemy; int16_t p1, p2; uint16_t sw, on, off; uint8_t p[2]; } PK act_t;
typedef struct { uint32_t name; int16_t image; uint16_t hp, sp, atk, def, spi, agi, p; uint32_t exp, gold; uint16_t drop; uint8_t drop_chance, crit, faint, flags; uint16_t n_acts; uint32_t acts; uint8_t attrs[32], states[64]; } PK enemy_t;
typedef struct { uint32_t name, title, skill_name; int16_t face; uint8_t face_index, level; int16_t sheet; uint8_t index, top; uint16_t crit, flags; int16_t exp_base, exp_more, exp_plus; uint16_t equip[5]; uint32_t stats, skills; uint16_t n_skills, bare; uint32_t commands, class_; uint8_t attrs[32], states[64]; } PK person_t;
typedef struct { uint32_t name; uint8_t kind, id; uint16_t p; } PK order_t;   /* RPG Maker 2003's: what each may be told in a fight */
enum { O_ATTACK, O_SKILL, O_SUBSKILL, O_DEFEND, O_ITEM, O_ESCAPE, O_SPECIAL, O_SUBS = 8 };
typedef struct { int16_t back, damage; uint8_t rate, bush; uint16_t sails; } PK terrain_t;   /* `sails`: 1 the boat, 2 the ship */
typedef struct { uint32_t troops; uint16_t n, steps; int16_t back; uint8_t save, p; } PK place_t;
typedef struct { char magic[4]; struct { uint32_t at, n; } t[9]; int16_t title, over; uint8_t menu[8]; uint32_t w_status, w_wait, w_active, w_class; } dbhead_t;
extern const dbhead_t *db;
#define ROW(k, type, i) ((const type *)AT(db, db->t[k].at) + ((uint32_t)(i) < db->t[k].n ? (i) : 0))
#define ITEM(i) ROW(0, item_t, i)
#define SKILL(i) ROW(1, skill_t, i)
#define STATE(i) ROW(2, state_t, i)
#define ATTR(i) ROW(3, attr_t, i)
#define ENEMY(i) ROW(4, enemy_t, i)
#define PERSON(i) ROW(5, person_t, i)
#define TERRAIN(i) ROW(6, terrain_t, i)
typedef struct { uint16_t troop, left, top, right, bottom, pad; uint64_t terrains; } PK fight_t;   /* one that may come at random, and where */
#define PLACE(i) ROW(8, place_t, i)
#define STR(o) ((o) ? (const char *)AT(db, o) : "")
const char *word(int k);

enum { HP, SP, ATK, DEF, SPI, AGI };
typedef struct { uint8_t level, sheet_index, face_index, faint; int16_t sheet, face; int32_t exp; int16_t hp, sp, mod[6]; uint16_t equip[5]; uint32_t states_then; uint8_t skills[52]; char name[14], title[14]; states_t states; } man_t;   /* `states_then`: where they were while they were thirty, which the games saved then still have */
#define MAN_THEN 124                                 /* what a man_t took: all but the last */
extern man_t men[64];
void party_start(void); int man_stat(const man_t *m, int k); int man_base(const man_t *m, int k); void man_level(man_t *m, int level); int man_exp_for(int id, int level); int man_gain(man_t *m, int exp); bool man_knows(const man_t *m, int skill); void man_learn(man_t *m, int skill, bool yes);
void man_wear(man_t *m, int slot, int item); bool man_can_wear(int id, int item); int worn_count(int item); void item_add(int id, int n); void man_hp(man_t *m, int by, bool may_die); void man_sp(man_t *m, int by); void man_state(man_t *m, int state, bool on); int man_shown_state(states_t states); void man_heal(man_t *m);
bool item_usable(int id, bool fight); bool item_use(int id, man_t *m); bool skill_usable(const man_t *m, int id, bool fight); bool skill_use(man_t *by, int id, man_t *on); int skill_cost(const man_t *m, int id); int man_weapon_flag(const man_t *m, uint32_t f);
/* menu.c: each one keeps the screen until it is done */
void menu_main(void); void menu_items(void); bool menu_save(void); bool menu_load(void); void menu_shop(int kind, int what, const int32_t *goods, int n, bool *bought); bool menu_inn(int kind, int price); bool menu_title(void); void menu_over(void); void menu_name(int id, bool letters);
bool save_write(int slot); bool save_read(int slot); typedef struct { bool there; char name[14]; int level, hp, n; int16_t face[4]; uint8_t index[4]; } slot_t; slot_t save_look(int slot);
/* battle.c */
enum { WON, FLED, LOST }; int battle(int troop, int back, bool can_flee, bool first);
/* main.c */
void present(void (*draw)(void)); void poll(void); extern bool nav_up, nav_down, nav_left, nav_right; void wait_frames(int n, void (*draw)(void));
