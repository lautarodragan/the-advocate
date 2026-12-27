/* RPG Maker 2003's fight of gauges: everybody's time grows, and who has theirs
 * full acts; the party is in sight, and what a blow takes is seen as a number.
 * Part of battle.c, which has what both kinds of fight share. tools/pack_gauge.py
 * makes gauge.bin. */
typedef struct { int16_t skin; uint8_t small, clear; uint16_t n_anims, n_states, n_actors, n_terrains, n_items, n_skills; uint32_t anims, states, actors, terrains, items, skills, autos, miss; } PK gauge_t;
typedef struct { int16_t top; uint16_t long_; int32_t lean; } PK grid_t; typedef struct { uint8_t move, more; } PK move_t;
enum { P_IDLE = 1, P_RIGHT, P_LEFT, P_SKILL, P_DEAD, P_HURT, P_DAZED, P_GUARD, P_WALK_LEFT, P_WALK_RIGHT, P_WON, P_ITEM }; enum { M_NONE, M_STEP, M_JUMP, M_MOVE }; enum { L_LOOP, L_WAIT, L_BACK };
#define FULL 300000
static gauge_t *G; static image_t *g_skin, *g_face[4]; static fighter_t *queue[16], *turn_of; static int n_queue; static bool grows, g_changed, g_seen, can_run; static int g_at = -1, g_slide, g_order[4], n_order;
static struct { image_t *img; int which, pose, loop, cycle; bool idle, hits; } body[4];
static struct { float x, y; int time, w; uint16_t *pix; } floats[12];
static int slot_of(const fighter_t *f) { return f - us; }

/* --- the numbers --- */
static void g_float(fighter_t *f, int color, const char *text) {
    if (!text[0]) return; int k = 0; for (int i = 1; i < 12; i++) if (floats[i].time < floats[k].time) k = i;
    rspq_wait(); if (!floats[k].pix) floats[k].pix = malloc_uncached(64 * 16 * 2); extern void ui_text_into(uint16_t *to, int w, int h, int color, const char *s); ui_text_into(floats[k].pix, 64, 16, color, text);
    floats[k].w = MIN(64, ui_width(text) + 1); floats[k].x = f->x - ui_width(text) / 2; floats[k].y = f->y - 12; floats[k].time = 30;
}
static void g_number(fighter_t *f, int n, bool good) { if (!G) return; char t[8]; snprintf(t, sizeof t, "%d", n); g_float(f, good ? 9 : 0, t); }
static void g_misses(fighter_t *f) { if (G) g_float(f, 0, G->miss ? (const char *)AT(G, G->miss) : ""); }

/* --- the party in sight --- */
static void g_pose(fighter_t *f, int pose, int loop) {
    if (!G || !f->m) return; int i = slot_of(f), a = f->m - men, size; a = a < G->n_actors ? ((int16_t *)AT(G, G->actors))[a] : 0; int which = a > 0 && a < G->n_anims ? ((int16_t *)AT(G, G->anims))[12 * a + pose - 1] : -1;
    body[i].pose = pose; body[i].loop = loop; body[i].cycle = 0; body[i].idle = false; body[i].hits = false;
    if (which & 0x4000) which = -1; if (which != body[i].which) { rspq_wait(); free(body[i].img); body[i].img = which >= 0 ? load("pose%03d.img", which, &size) : NULL; body[i].which = which; }
}
static int g_rest_pose(fighter_t *f) {
    if (f->guard) return P_GUARD; states_t st = f->m->states; int s = man_shown_state(st); if (st & 1) s = 1; return s && s < G->n_states ? ((uint8_t *)AT(G, G->states))[s] : P_IDLE;
}
static void g_rest(fighter_t *f) { int p = g_rest_pose(f); g_pose(f, p, p == P_DEAD ? L_WAIT : L_LOOP); body[slot_of(f)].idle = true; }
static void g_bodies(void) {
    static const uint8_t slow[] = {40, 30};
    for (int i = 0; i < n_party; i++) {
        fighter_t *f = &us[i]; int p = body[i].pose; if (body[i].idle && p != g_rest_pose(f) && p != P_WON && p != P_WALK_RIGHT) g_rest(f); p = body[i].pose;
        bool long_ = body[i].idle || body[i].hits || p == P_WALK_LEFT || p == P_WALK_RIGHT || p == P_WON; if (++body[i].cycle < slow[!long_]) continue;
        if (body[i].loop == L_LOOP) body[i].cycle = 0; else if (body[i].loop == L_WAIT) { body[i].cycle--; body[i].idle = true; } else g_rest(f);
    }
    for (int k = 0; k < 12; k++) if (floats[k].time > 0) { int t = floats[k].time--; if (!(t & 1)) floats[k].y += t <= 10 ? 1 : t < 20 ? 0 : -1; }
}
static uint16_t *lit(fighter_t *f, image_t *m) {
    uint16_t *lut = tint_pal(m, tone.r, tone.g, tone.b, tone.s, true); if (f->flash > 0) { int w = MIN(31, (int)f->flash); for (int k = 1; k < 256; k++) { int v = lut[k], R = v >> 11, G_ = v >> 6 & 31, B = v >> 1 & 31; lut[k] = (R + (f->rgb[0] - R) * w / 31) << 11 | (G_ + (f->rgb[1] - G_) * w / 31) << 6 | (B + (f->rgb[2] - B) * w / 31) << 1 | 1; } } return lut;
}
static void g_draw_party(int sx) {
    static const uint8_t step_[] = {0, 1, 2, 1, 0};
    for (int i = 0; i < n_party; i++) {
        image_t *m = body[i].img; if (!m || !us[i].here) continue; int k = us[i].guard ? 0 : body[i].hits ? MIN(2, body[i].cycle / 10) : step_[MIN(4, body[i].cycle / 10)];
        rdpq_set_mode_standard(); rdpq_mode_tlut(TLUT_RGBA16); rdpq_mode_alphacompare(1); rdpq_tex_upload_tlut(lit(&us[i], m), 0, 256); surface_t s = surface_make(m->pix, FMT_CI8, m->w, m->h, m->stride);
        rdpq_tex_blit(&s, us[i].x - 24 + sx, us[i].y - 24, &(rdpq_blitparms_t){.s0 = 48 * k, .width = 48});
    }
}

/* --- each one's face, and their three gauges --- */
static void g_piece(const surface_t *s, int x, int y, int w, int h, int sx, int sy, int sw) { if (w <= 0) return; rdpq_tex_upload_sub(TILE0, s, NULL, sx, sy, sx + sw, sy + h); rdpq_texture_rectangle_scaled(TILE0, x, y, x + w, y + h, sx, sy, sx + sw, sy + h); }
static void g_digits(const surface_t *s, int x, int y, int v) { v = MIN(9999, MAX(0, v)); for (int k = 3; k >= 0; k--, v /= 10) { g_piece(s, x + 8 * k, y, 8, 16, v % 10 * 8, 80, 8); if (v < 10) break; } }
static void g_draw_status(void) {
    if (!g_seen) return; int y = G->small ? 172 + 17 : 160 + 24, h = MIN(48, SH - y);
    for (int i = 0; i < n_party; i++) {
        int x = 80 * i + g_slide; man_t *m = us[i].m; image_t *f = g_face[i];
        if (f) { rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(tint_pal(f, 100, 100, 100, 100, true), 0, 256); surface_t s = surface_make(f->pix, FMT_CI8, 48, 48, 48); rdpq_tex_blit(&s, x, y, &(rdpq_blitparms_t){.height = h}); }
        if (!g_skin) continue; static uint16_t *lut; if (!lut) lut = malloc_uncached(512); if (!i) for (int k = 0; k < 256; k++) lut[k] = k ? (g_skin->pal[3 * k] >> 3) << 11 | (g_skin->pal[3 * k + 1] >> 3) << 6 | (g_skin->pal[3 * k + 2] >> 3) << 1 | 1 : 0;
        rdpq_set_mode_standard(); rdpq_mode_tlut(TLUT_RGBA16); rdpq_mode_alphacompare(1); rdpq_tex_upload_tlut(lut, 0, 256); surface_t s = surface_make(g_skin->pix, FMT_CI8, g_skin->w, g_skin->h, g_skin->stride);
        for (int k = 0; k < 3; k++) { int Y = y + 16 * k; g_piece(&s, x + 32, Y, 16, 16, 0, 32 + 16 * k, 16); g_piece(&s, x + 48, Y, 25, 16, 16, 32 + 16 * k, 16); g_piece(&s, x + 73, Y, 16, 16, 32, 32 + 16 * k, 16);
            int v = k == 0 ? m->hp : k == 1 ? m->sp : us[i].gauge, top = k == 0 ? man_stat(m, HP) : k == 1 ? man_stat(m, SP) : FULL; if (top > 0) g_piece(&s, x + 48, Y, 25LL * v / top, 16, v == top ? 64 : 48, 32 + 16 * k, 16); }
        g_digits(&s, x + 40, y, m->hp); g_digits(&s, x + 40, y + 16, m->sp);
    }
}
static fighter_t *g_hand; static bool g_hand_us;     /* whom the hand points at */
static void g_draw_over(void) {
    for (int k = 0; k < 12; k++) if (floats[k].time > 0) { rdpq_set_mode_copy(true); surface_t s = surface_make_linear(floats[k].pix, FMT_RGBA16, 64, 16); rdpq_tex_blit(&s, floats[k].x, floats[k].y, &(rdpq_blitparms_t){.width = floats[k].w}); }
    if (!g_hand || !g_skin) return; static const uint8_t f[] = {0, 1, 2, 1}; rdpq_set_mode_copy(true); rdpq_mode_tlut(TLUT_RGBA16); rdpq_tex_upload_tlut(tint_pal(g_skin, 100, 100, 100, 100, true), 0, 256); surface_t s = surface_make(g_skin->pix, FMT_CI8, g_skin->w, g_skin->h, g_skin->stride);
    int x = g_hand_us ? g_hand->x : g_hand->x + (g_hand->img ? g_hand->img->w / 2 : 0), y = g_hand_us ? g_hand->y - 40 : g_hand->y; rdpq_tex_blit(&s, x, y, &(rdpq_blitparms_t){.s0 = 16 * f[beat / 15 & 3], .t0 = g_hand_us ? 16 : 0, .width = 16, .height = 16});
}
static void g_flash(fighter_t *f, int power, int time) { f->rgb[0] = f->rgb[1] = f->rgb[2] = 31; f->flash = power; f->flash_time = time; }

/* --- where each stands: RPG Maker 2003's own table --- */
static grid_t g_grid; static float g_tall;
static void g_stand(grid_t g, float tall) {        /* the party */
    static const uint8_t down[4][4] = {{50}, {0, 100}, {0, 50, 100}, {0, 33, 66, 100}}; g_grid = g; g_tall = tall;
    for (int i = 0; i < n_party; i++) { us[i].x = 320 - ((int)((100 - down[n_party - 1][i]) * (g.lean / 1000.f) / 100) + 48); us[i].y = g.top + (int)(tall * down[n_party - 1][i] / 100) - 24; us[i].x = MAX(24, MIN(296, us[i].x)); }
}
static void g_places(int ground) {
    static const uint8_t foe_down[8][8] = {{50}, {0, 100}, {0, 100, 50}, {0, 75, 25, 100}, {0, 50, 100, 25, 75}, {0, 40, 80, 20, 60, 100}, {0, 33, 66, 100, 25, 50, 100}, {0, 28, 56, 84, 14, 42, 70, 98}},
        across[8][8] = {{50}, {0, 100}, {0, 50, 100}, {0, 33, 66, 100}, {0, 25, 50, 75, 100}, {0, 0, 50, 50, 100, 100}, {0, 25, 33, 50, 66, 75, 100}, {0, 0, 33, 33, 66, 66, 100, 100}}, more[8][8] = {{0}, {24, 24}, {48, 48, 48}, {48, 48, 48, 48}, {56, 56, 56, 8, 8}, {56, 56, 56, 8, 8, 8}, {64, 64, 64, 64, 16, 16, 16}, {64, 64, 64, 64, 16, 16, 16, 16}};
    grid_t g = {112, 392, 16000}; if (ground > 0 && ground < G->n_terrains) g = ((grid_t *)AT(G, G->terrains))[ground]; float tall = sinf(g.long_ / 1000.f) * 120;
    g_stand(g, tall);
    bool lined = ((uint8_t *)AT(G, G->autos))[troop_id]; int n = 0, k = 0; for (int i = 0; i < n_foe; i++) n += foe[i].here;
    for (int i = 0; i < n_foe; i++) {
        fighter_t *f = &foe[i]; int w = f->img ? f->img->w / 2 : 0, h = f->img ? f->img->h / 2 : 0;
        if (lined) { int at = f->here ? k++ : i, of = (f->here ? n : n_foe) - 1; f->x = (int)((100 - across[of][at]) * (g.lean / 1000.f) / 100) + more[of][at] + w; f->y = g.top + (int)(tall * foe_down[of][at] / 100) - h; }
        f->y = MAX(h, MIN(240 - h, f->y));
    }
}

/* --- time --- */
static bool g_ready(fighter_t *f) { return f->gauge >= FULL && alive(f) && stops(f) != 1; }
static void g_push(fighter_t *f) { f->gauge = 0; f->waits = true; queue[n_queue++] = f; }
#ifdef PLAY
volatile int play_full;                               /* a test: the enemies' time is full now */
#endif
static void g_tick(void) {
    if (grows && !talking && !fight_run.on && !playing) {
#ifdef PLAY
        if (play_full) { play_full = 0; for (int i = 0; i < n_foe; i++) if (!foe[i].waits) foe[i].gauge = FULL; }
#endif
        int sum = 0; for (int i = 0; i < n_foe; i++) if (foe[i].here) sum += stat_of(&foe[i], AGI); for (int i = 0; i < n_party; i++) sum += stat_of(&us[i], AGI); sum *= 100;
        for (int i = 0; i < n_foe + n_party; i++) { fighter_t *f = i < n_foe ? &foe[i] : &us[i - n_foe]; if (f->waits || !alive(f) || (f->m && stops(f) == 1)) continue; f->gauge = MIN(FULL, f->gauge + FULL / MAX(1, sum / (stat_of(f, AGI) + 1))); }
        for (int i = 0; i < n_foe; i++) if (foe[i].gauge >= FULL && !foe[i].waits && alive(&foe[i])) { think(&foe[i]); g_push(&foe[i]); }
    }
    /* Who is first of those that may be told what to do. */
    for (int i = 0; i < n_order; i++) if (g_order[i] >= n_party || !g_ready(&us[g_order[i]])) { memmove(g_order + i, g_order + i + 1, (n_order - i - 1) * sizeof *g_order); n_order--; i--; }
    for (int i = 0; i < n_party; i++) if (g_ready(&us[i]) && !us[i].waits) { bool in = false; for (int k = 0; k < n_order; k++) in |= g_order[k] == i; if (!in && n_order < 4) g_order[n_order++] = i; }
}
/* Those nobody tells: by themselves, or out of themselves. */
static void auto_act(fighter_t *f);
static void g_own_will(bool every) { for (int i = 0; i < n_party; i++) { fighter_t *f = &us[i]; if (f->waits || !g_ready(f) || !(every || stops(f) || PERSON(f->m - men)->flags & 4)) continue; auto_act(f); f->told = -1; g_push(f); } }

/* --- acting --- */
static void g_wait(int least, int most) {
#ifdef FIGHT
    least = most = 2;
#endif
    for (int i = 0; i < most; i++) { frame(); if (i >= least && held.a) break; } }
static void g_note(const char *s) { ui_begin(); if (s[0]) { ui_window(0, 0, SW, 32); ui_text(8, 10, 0, s); } }
static void g_settle(fighter_t *f) { if (G && f->m) while (!body[slot_of(f)].idle) frame(); }
static const move_t *g_move(fighter_t *f, bool skill, int id) { static const move_t none = {0, P_SKILL - 1}; int who = f->m ? f->m - men : 0; return who < 1 || who > 10 || id < 1 || id >= (skill ? G->n_skills : G->n_items) ? &none : (move_t *)AT(G, skill ? G->skills : G->items) + 10 * id + who - 1; }
static int away_x, away_y; static uint8_t away;      /* how whoever acts left their place, and from where */
static void g_walk(fighter_t *f, int tx, int ty, bool back) {
    for (int k = 2; k < 27; k += 2) { int at = MIN(25, k); if (back) at = 25 - at; f->x = away_x + (tx - away_x) * at / 25; f->y = away_y + (ty - away_y) * at / 25 - (away == M_JUMP ? (int)(12.5f * sinf(3.14159f * at / 25)) : 0); frame(); }
}
static int goes_x, goes_y;
static void g_goes(fighter_t *f, fighter_t *t, int how) {
    if (!f->m || away || !how) return; away = how; away_x = f->x; away_y = f->y; g_pose(f, P_WALK_LEFT, L_LOOP); goes_x = f->x - 25; goes_y = f->y;
    if (how == M_MOVE) { if (t && !t->m) { goes_x = t->x + (t->img ? t->img->w / 2 : 0); goes_y = t->y; } else goes_x = f->x; }
    g_walk(f, goes_x, goes_y, false);
}
static void g_comes_back(fighter_t *f, bool blow) { if (!away || !f->m) return; g_pose(f, blow || away == M_MOVE ? P_WALK_RIGHT : P_WALK_LEFT, L_LOOP); g_walk(f, goes_x, goes_y, true); f->x = away_x; f->y = away_y; away = 0; g_rest(f); }
/* A blow's, a skill's or a thing's, before what is seen of it on whoever it is for. */
static void g_strikes(fighter_t *f, fighter_t *t, int item) { if (!G || !f->m) return; g_goes(f, t, g_move(f, false, item)->move); g_pose(f, P_RIGHT, L_WAIT); body[slot_of(f)].hits = true; frame(); }
static void g_casts(fighter_t *f, fighter_t *t, int skill) { if (!G) return; const move_t *m = g_move(f, true, skill); if (f->m) { g_goes(f, t, m->move); g_pose(f, m->more + 1, L_WAIT); } frame(); }
static void pages(int asked); static void act(fighter_t *f); static void wear_off(fighter_t *f);
enum { BEFORE = 8 | 128 | 256 | 512, AFTER = 1 | 2 | 4 | 16 | 32 | 64 };
static void g_do_all(void) {
    bool grew = grows; grows = false; g_hand = NULL;
    while (n_queue && !done()) {
        fighter_t *f = queue[0]; memmove(queue, queue + 1, --n_queue * sizeof *queue); f->waits = false; turn_++; f->turns++; memset(page_done, 0, troop->n_pages); acted = f; ui_begin();
        pages(BEFORE); if (done()) break; if (!(f = acted)) continue;   /* they left */
        if (alive(f) && f->here && !(!f->m && first_)) {
            if (f->act != A_GUARD) f->guard = false; if (!f->m && f->act != A_NONE && stops(f) != 1) g_flash(f, 32, 48);
            for (int i = 0; i < n_party; i++) wear_off(&us[i]); for (int i = 0; i < n_foe; i++) wear_off(&foe[i]);
            act(f); g_settle(f); if (f->m) { g_comes_back(f, f->act == A_ATTACK); if (!f->guard && alive(f)) g_rest(f); } while (playing) frame(); g_note(""); first_ = false;
            if (!done() && (!f->m || f->act == A_ATTACK || f->act == A_SKILL)) pages(AFTER);
        }
        acted = NULL;
    }
    grows = grew; dirty = true;
}

/* --- what the player says --- */
static int g_high(void) { return G->small ? 14 : 16; }
static void g_list(int x, int y, int w, const char *const *t, int n, int at, int grey) { int h = G->small ? 68 : 80, in = G->small ? 5 : 8, top = MAX(0, at - 3); ui_window(x, y, w, h); for (int i = top; i < n && i < top + 4; i++) { int Y = y + in + (i - top) * g_high(); if (i == at) ui_cursor(x + 4, Y, w - 8, g_high(), beat); ui_text(x + 8, Y + (G->small ? 1 : 2), grey >> i & 1 ? 3 : 0, t[i]); } }
#define G_LOW (G->small ? 172 : 160)
#define G_MID (G->small ? 92 : 80)
static int g_foe(void) {
    int at = 0; g_hand_us = false; dirty = true;
    while (true) {
        int l[8], n = 0; for (int i = 0; i < n_foe; i++) if (alive(&foe[i])) l[n++] = i; if (!n) { g_hand = NULL; return -1; } at = MIN(at, n - 1); g_hand = &foe[l[at]]; if (beat % 30 == 0) g_flash(g_hand, 24, 16);
        if (dirty) { dirty = false; ui_begin(); states_t st = g_hand->states; if (st) { ui_window(0, 0, SW, 32); int x = 8; for (int s = 1; s < STATES && x < 280; s++) if (st >> (s - 1) & 1) x += ui_text(x, 10, STATE(s)->color, STR(STATE(s)->name)) + 12; } }
        frame(); int was = at; if (nav_down || nav_right) at = (at + 1) % n; if (nav_up || nav_left) at = (at + n - 1) % n; if (at != was) { se(SE_CURSOR); dirty = true; }
        if (pressed.b) { se(SE_BACK); g_hand = NULL; dirty = true; return -1; } if (pressed.a) { se(SE_OK); g_hand = NULL; dirty = true; return l[at]; }
    }
}
static int g_us(int at) {
    g_hand_us = true; ui_begin();
    while (true) { g_hand = &us[at]; if (beat % 30 == 0) g_flash(g_hand, 24, 16); frame(); int was = at; if (nav_down || nav_right) at = (at + 1) % n_party; if (nav_up || nav_left) at = (at + n_party - 1) % n_party; if (at != was) se(SE_CURSOR); if (pressed.b) { se(SE_BACK); g_hand = NULL; dirty = true; return -1; } if (pressed.a) { se(SE_OK); g_hand = NULL; dirty = true; return at; } }
}
static int g_pick(int skills, man_t *m) {
    int at = 0, top = 0, y = G->small ? 76 : 64, h = G->small ? 68 : 80, in = G->small ? 5 : 8; n_list = 0; if (skills) { for (int i = 1; i < (int)db->t[1].n && i < 416; i++) if (man_knows(m, i) && (skills == 1 ? SKILL(i)->type < 4 : SKILL(i)->type == skills - 4)) list[n_list++] = i; } else for (int i = 1; i < 1000 && n_list < 416; i++) if (items[i]) list[n_list++] = i; dirty = true;
    while (true) {
        if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); ui_window(0, 0, SW, 32); if (n_list) ui_text(8, 10, 0, STR(skills ? SKILL(list[at])->about : ITEM(list[at])->about)); ui_window(0, y, SW, h); if (!n_list) ui_cursor(4, y + in, 152, g_high(), beat);
            for (int i = top * 2; i < n_list && i < top * 2 + 8; i++) { int x = 8 + (i & 1) * 160, Y = y + in + (i / 2 - top) * g_high(), id = list[i]; bool ok = skills ? skill_usable(m, id, true) : item_usable(id, true); if (i == at) ui_cursor(x - 4, Y, 152, g_high(), beat); int c = ok ? 0 : 3, Z = Y + (G->small ? 1 : 2); ui_text(x, Z, c, STR(skills ? SKILL(id)->name : ITEM(id)->name)); ui_text(x + 126, Z, c, skills ? "-" : ":"); ui_num(x + 144, Z, c, skills ? skill_cost(m, id) : items[id]); } }
        frame(); at = step(at, n_list, 2); int r = at / 2; top = r < top ? r : r > top + 3 ? r - 3 : top; if (pressed.b) { se(SE_BACK); return -1; } if (pressed.a && n_list) { if (skills ? skill_usable(m, list[at], true) : item_usable(list[at], true)) { se(SE_OK); return list[at]; } se(SE_NO); }
    }
}
static int g_orders(fighter_t *f, const char **w, int *kind, int *id) {
    int n = 0; const person_t *q = PERSON(f->m - men); const char *sk = STR(q->skill_name); if (q->commands) for (const order_t *o = AT(db, q->commands); o->id && n < 7; o++, n++) { w[n] = o->kind == O_SKILL && sk[0] ? sk : STR(o->name); kind[n] = o->kind; id[n] = o->id; } return n;
}
enum { G_OPTIONS, G_WHO, G_AUTO };
/* One of them is told what to do; where to go on from. */
static int g_command(int i) {
    fighter_t *f = &us[i]; const char *w[8]; int kind[8], id[8], n = g_orders(f, w, kind, id), at = 0; extern bool fight_waits; dirty = true;
    while (true) {
        grows = !fight_waits; if (n_queue) { g_changed = false; g_do_all(); if (done() || g_changed || !g_ready(f)) return G_WHO; }
        int grey = 0; for (int k = 0; k < n; k++) if (kind[k] == O_ESCAPE && !can_run) grey |= 1 << k;
        if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); g_list(0, G_MID, 76, w, n, at, grey); }
        asking = 2; frame(); at = step(at, n, 1); if (pressed.b) { se(SE_BACK); return G_OPTIONS; } if (!pressed.a || !n) continue; int o = kind[at], k = 0, t; if (grey >> at & 1) { se(SE_NO); continue; } se(SE_OK); f->told = id[at]; f->ally = false; f->target = -1;
        if (o == O_ATTACK) { if ((k = g_foe()) < 0) continue; f->act = A_ATTACK; f->target = k; }
        else if (o == O_DEFEND) { f->act = A_GUARD; f->guard = true; g_rest(f); } else if (o == O_SPECIAL) f->act = A_SPECIAL; else if (o == O_ESCAPE) f->act = A_FLEE;
        else {
            bool skill = o != O_ITEM; t = -1; while (t < 0) {
                k = g_pick(skill ? o == O_SKILL ? 1 : o : 0, f->m); if (k < 0) break; int scope = skill ? SKILL(k)->type == 3 ? TO_SELF : SKILL(k)->scope : ITEM(k)->type == IT_SPECIAL ? SKILL(ITEM(k)->skill)->scope : ITEM(k)->type == IT_SWITCH ? TO_SELF : ITEM(k)->flags & I_PARTY ? TO_PARTY : TO_ALLY;
                t = scope == TO_ENEMY ? g_foe() : scope == TO_ALLY ? g_us(i) : 0; if (t < 0) continue; f->act = skill ? A_SKILL : A_ITEM; f->arg = k; f->target = scope == TO_SELF ? i : t; f->ally = scope >= TO_SELF; }
            dirty = true; if (t < 0) continue;
        }
        g_push(f); asking = 0; ui_begin(); return G_WHO;
    }
}
static int g_who(bool by_themselves) {
    grows = true; g_at = -1; dirty = true; ui_begin();
    while (true) {
        grows = true; g_own_will(by_themselves); if (n_queue) { g_do_all(); ui_begin(); } if (done()) return G_WHO; if (by_themselves) { asking = 3; frame(); if (pressed.b) { se(SE_BACK); return G_OPTIONS; } continue; }
        int was = g_at; if (g_at >= n_party || g_at < 0 || !g_ready(&us[g_at])) g_at = n_order ? g_order[0] : -1; if (g_at != was) dirty = true;
        if (dirty) { dirty = false; ui_begin(); if (g_at >= 0) { const char *w[8]; int kind[8], id[8], n = g_orders(&us[g_at], w, kind, id); g_list(0, G_MID, 76, w, MIN(n, 4), -1, 0); } }
        g_hand = g_at >= 0 ? &us[g_at] : NULL; g_hand_us = true; if (g_hand && beat % 30 == 0) g_flash(g_hand, 24, 16); asking = g_at >= 0 ? 2 : 0; frame();
        if (g_at >= 0) { int d = nav_down || nav_right ? 1 : nav_up || nav_left ? n_party - 1 : 0; if (d) { se(SE_CURSOR); for (int k = 1; k < n_party; k++) { int q = (g_at + d * k) % n_party; if (g_ready(&us[q])) { g_at = q; dirty = true; break; } } } }
        if (pressed.b) { se(SE_BACK); g_hand = NULL; return G_OPTIONS; }
        if (pressed.a && g_at >= 0) { g_hand = NULL; se(SE_OK); int r = g_command(g_at); dirty = true; if (r != G_WHO) return r; if (done()) return r; }
    }
}
static int g_options(void) {
    grows = false; const char *w[3] = {word(T_BATTLE_FIGHT), word(T_BATTLE_AUTO), word(T_BATTLE_ESCAPE)}; int at = 0, r = -1, back_ = g_slide < 76; bool flee = can_run && !turn_ && first_; dirty = true; while (n_queue) { fighter_t *f = queue[--n_queue]; f->waits = false; f->gauge = FULL; }   /* who was about to act still is */
    for (int k = 0; back_ && k <= 8; k++) { g_slide = 76 * k / 8; ui_begin(); g_list(g_slide - 76, G_LOW, 76, w, 3, at, flee ? 0 : 4); frame(); }
    while (r < 0) { if (dirty || beat % 10 == 0) { dirty = false; ui_begin(); g_list(0, G_LOW, 76, w, 3, at, flee ? 0 : 4); } asking = 1; frame(); at = step(at, 3, 1); if (!pressed.a) continue; if (at == 2) { if (!flee) { se(SE_NO); continue; } se(SE_OK); fled_ = true; return G_WHO; } se(SE_OK); r = at ? G_AUTO : G_WHO; }
    asking = 0; for (int k = 7; k >= 0; k--) { g_slide = 76 * k / 8; ui_begin(); g_list(g_slide - 76, G_LOW, 76, w, 3, at, flee ? 0 : 4); frame(); } ui_begin(); return r;
}
static void g_key(void) { asking = 4; do frame(); while (!pressed.a && !pressed.b); }
static void g_faces(void) {
    int size; rspq_wait(); for (int i = 0; i < 4; i++) { free(g_face[i]); g_face[i] = NULL; }
    for (int i = 0; i < n_party; i++) { man_t *m = us[i].m; if (m->face < 0) continue; image_t *all = load("face%03d.img", m->face, &size); if (!all) continue; image_t *f = memalign(16, sizeof *f + 48 * 48 + 16); if (f) { memcpy(f, all, sizeof *f); f->w = f->h = f->stride = 48; for (int y = 0; y < 48; y++) memcpy(f->pix + 48 * y, all->pix + (m->face_index / 4 * 48 + y) * all->stride + m->face_index % 4 * 48, 48); data_cache_hit_writeback(f->pix, 48 * 48); g_face[i] = f; } free(all); }
}
/* A page brought somebody, or took them: who was where goes with them. */
static void g_party_now(const fighter_t *was) {
    bool came = false; for (int i = 0; i < n_party; i++) { bool old = false; for (int k = 0; k < 4; k++) old |= was[k].m == us[i].m; came |= !old; }
#define NOW(f) ({ fighter_t *f_ = (f), *to = NULL; if (f_ < us || f_ >= us + 4) to = f_; else for (int k_ = 0; k_ < n_party; k_++) if (us[k_].m == was[f_ - us].m) to = &us[k_]; to; })
    int n = 0; for (int i = 0; i < n_queue; i++) { fighter_t *f = NOW(queue[i]); if (f) queue[n++] = f; } n_queue = n; if (acted) acted = NOW(acted);
    rspq_wait(); for (int i = 0; i < 4; i++) { free(body[i].img); memset(&body[i], 0, sizeof body[i]); body[i].which = -2; } g_faces(); n_order = 0; g_at = -1; g_hand = NULL; g_changed = true;
    if (came) g_stand(g_grid, g_tall); for (int i = 0; i < n_party; i++) g_rest(&us[i]);
}
static void g_start(int ground) {
    int size; n_queue = n_order = 0; g_at = -1; away = 0; g_slide = 76; g_seen = false; g_hand = NULL; memset(body, 0, sizeof body); g_skin = G->skin >= 0 ? load("gauge%03d.img", G->skin, &size) : NULL; for (int k = 0; k < 12; k++) floats[k].time = 0;
    for (int i = 0; i < n_party; i++) { body[i].which = -2; us[i].gauge = !alive(&us[i]) ? 0 : first_ || man_weapon_flag(us[i].m, I_FIRST) ? FULL : FULL / 2; } for (int i = 0; i < n_foe; i++) foe[i].gauge = first_ || !foe[i].here ? 0 : FULL / 2;
    g_places(ground); for (int i = 0; i < n_party; i++) g_rest(&us[i]);
    g_faces();
}
static void g_fight(void) {
    int at = G_OPTIONS; pages(~0); g_seen = true;
#ifdef FIGHT
    g_slide = 0; at = G_AUTO; while (!done() && turn_ < 14) { grows = true; g_own_will(true); g_do_all(); for (int k = 0; k < 20; k++) g_tick(); if (!done()) frame(); } over_ |= !done(); return;
#endif
    while (!done()) at = at == G_OPTIONS ? g_options() : g_who(at == G_AUTO);
}
static void g_runs(void) { ui_begin(); se(SE_ESCAPE); for (int i = 0; i < n_party; i++) if (alive(&us[i])) g_pose(&us[i], P_WALK_RIGHT, L_LOOP); for (int k = 0; k < 30; k++) { for (int i = 0; i < n_party; i++) us[i].x += 6; frame(); } }
static void g_told(const char *f, ...) { char t[80]; va_list a; va_start(a, f); vsnprintf(t, sizeof t, f, a); va_end(a); g_note(t);
#ifdef FIGHT
    pause_(4); return;
#endif
    if (!hurried) g_key(); }
static void g_ends(void) { rspq_wait(); for (int i = 0; i < 4; i++) { free(body[i].img); free(g_face[i]); g_face[i] = NULL; } memset(body, 0, sizeof body); free(g_skin); g_skin = NULL; free(G); G = NULL; }
