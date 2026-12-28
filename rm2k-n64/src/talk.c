/* The message box: RM2k's letters, codes and pace. */
#include "rm2k.h"
bool talking; int chosen = -1; int face_sheet = -1, face_index; bool face_right, face_turned; int box_place = 2; bool box_clear, box_fixed;
static char text[600]; static int len, at, lines, choices, cancel, pick, wait, speed, x, y, color, counter, top, blink, held_at; static bool fast, kill, waiting, ended; static int digits, num, num_at, num_var; static void again(void); extern bool nav_up, nav_down, nav_left, nav_right;
int icon_of(int dollar, int c), ui_icon(int x, int y, int color, int k);
static void line_x(void) { x = face_sheet >= 0 && !face_right ? 80 : 8; }                 /* past a face and its sixteen pixels */
static int number(int *i) { int v = 0; if (text[*i] != '[') return -1; ++*i; bool var = false; while (*i < len && text[*i] != ']') { char c = text[(*i)++]; if (c == '\\') { var = true; ++*i; } else if (c >= '0' && c <= '9') v = v * 10 + c - '0'; } ++*i; return var ? vars[in_(v, 5001)] : v; }
bool talk_gold; int talk_poor;                        /* for an inn: the money in a window of its own, and the choices that cannot be taken, a bit each */
static void box(void) {
    extern void gold_window(int x, int y, int w); ui_begin(); if (talk_gold) gold_window(SW - 88, top ? 0 : SH - 32, 88);
    ui_top = top; ui_bottom = top + 80; if (!box_clear) ui_window(0, top, SW, 80); if (talk_gold) { ui_top = 0; ui_bottom = SH; }
}
void talk_start(const char *const *l, int n, int picks, int back) {
#ifdef PLAY
    extern volatile int play_talks; play_talks++;
#endif
    len = 0; digits = 0; lines = n; choices = picks; cancel = back;
    for (int i = 0; i < n; i++) {
        if (i >= n - picks) { text[len++] = ' '; text[len++] = ' '; }
        for (const char *s = l[i]; *s && len < 500; s++) {
            /* Names and numbers go in before it is written. */
            if (*s == '\\' && ((s[1] | 32) == 'v' || (s[1] | 32) == 'n') && s[2] == '[') {
                bool var = (s[1] | 32) == 'v'; int v = 0; bool in = false; s += 3; while (*s && *s != ']') { if (*s == '\\') { in = true; s++; if (*s) s++; continue; } if (*s >= '0' && *s <= '9') v = v * 10 + *s - '0'; s++; } while (in && s[1] == ']') s++;
                if (in) v = vars[in_(v, 5001)];
                if (var) len += snprintf(text + len, 12, "%ld", vars[in_(v, 5001)]); else { const char *a = actor_name(v ? v : party[0]); len += snprintf(text + len, 16, "%.12s", a); }
                if (!*s) break;
                continue;
            }
            text[len++] = *s;
        }
        text[len++] = '\n';
    }
    /* It keeps off the hero, unless the game says not to. */
    extern void camera(void); camera(); int hy = on_y(&hero) + 16, place = box_place;
    if (!box_fixed && !hero.hidden) { if (place == 0) place = hy > 112 ? 0 : 2; else if (place == 1) place = hy <= 112 ? 2 : hy >= 160 ? 0 : 1; else place = hy >= 160 ? 0 : 2; }
    top = place * 80; at = 0; wait = 0; speed = 1; color = 0; y = 0; counter = 0; pick = 0; blink = 0; held_at = 0; fast = kill = waiting = ended = false; talking = true; chosen = -1; line_x();
    box();
    if (face_sheet >= 0) ui_face(face_sheet, face_index, face_right ? 256 : 16, top + 16, face_turned);
}
/* Digits to put in, each its own: up and down change it, left and right go to another. */

static void number_draw(void) { line_x(); int Y = top + 8 + 16 * (lines - 1), ten = 1; for (int i = 1; i < digits; i++) ten *= 10; for (int i = 0; i < digits; i++, ten /= 10) { if (i == num_at) ui_cursor(x + 8 + i * 12, Y, 14, 16, blink); char d[2] = {'0' + num / MAX(1, ten) % 10, 0}; ui_text(x + 12 + i * 12, Y + 2, 0, d); } }
void talk_number(const char *const *l, int n, int many, int var) { static const char *empty[4]; for (int i = 0; i < n; i++) empty[i] = l[i]; empty[n] = ""; talk_start(empty, n + 1, 0, 0); digits = MAX(1, MIN(7, many)); num = num_at = 0; num_var = var; }
static void number_ask(void) {
    int was = num, at_ = num_at, ten = 1; for (int i = num_at + 1; i < digits; i++) ten *= 10; int d = num / ten % 10;
    if (nav_up) num += (d == 9 ? -9 : 1) * ten; if (nav_down) num += (d == 0 ? 9 : -1) * ten; if (nav_right) num_at = (num_at + 1) % digits; if (nav_left) num_at = (num_at + digits - 1) % digits;
    if (was != num || at_ != num_at) se(SE_CURSOR); if (was != num || at_ != num_at || blink % 10 == 0) again();
    if (pressed.a) { se(SE_OK); vars[in_(num_var, 5001)] = num; must_refresh = true; talking = false; digits = 0; }
}
/* What is written at `i`, a letter or a code, and where the next one is: the
 * same for a text as it comes and for one painted again under a cursor. */
static int put(int i, int *in) {
    char c = text[i++]; if (c == '\n') { y++; line_x(); return i; }
    if (c == '\\' && i < len) {
        char k = text[i++];
        if ((k | 32) == 'c') { int v = number(&i); *in = v < 0 || v > 19 ? 0 : v; }
        else if ((k | 32) == 's') { int v = number(&i); speed = MAX(1, MIN(20, v)); }
        else if (k == '\\') x += ui_letter(x, top + 10 + 16 * y, *in, '\\');
        else if (k == '_') x += 3;
        return i;
    }
    int ic = icon_of(c, i < len ? text[i] : 0); if (ic >= 0) { x += ui_icon(x, top + 10 + 16 * y, *in, ic); return i + 1; }
    x += ui_letter(x, top + 10 + 16 * y, *in, (uint8_t)c); return i;
}
static void again(void) {                            /* what is written so far; a choice, with its cursor */
    int upto = at; box(); if (face_sheet >= 0) ui_face(face_sheet, face_index, face_right ? 256 : 16, top + 16, face_turned);
    line_x(); if (!ended) {} else if (digits) number_draw(); else if (choices) ui_cursor(x - 4 + 4, top + 8 + 16 * (lines - choices + pick), SW - x - 8 - (face_sheet >= 0 && face_right ? 72 : 0), 16, blink); y = 0; int c = 0;
    for (int i = 0; i < upto;) { if (talk_gold && y >= lines - choices) c = talk_poor >> (y - lines + choices) & 1 ? 3 : 0; i = put(i, &c); }
}
void talk_again(void) { if (talking) again(); }      /* after something that painted over it: as far as it was written */
static void write_on(void) {
    while (true) {
        if (wait > 0) { wait--; return; }
        if (at >= len) { ended = true; if (kill && !choices && !digits) talking = false; return; }
        char c = text[at], k = c == '\\' && at + 1 < len ? text[at + 1] : 0; at = put(at, &color);
        if (c == '\n') { fast = false; counter = 0; continue; }
        if (k) {
            int f = 0;
            switch (k) {
            case 'c': case 'C': case 's': case 'S': case '\\': break;
            case '_': f = 1; break;
            case '!': waiting = true; blink = 0; return;
            case '^': kill = true; f = speed; break;
            case '>': fast = true; break;
            case '<': fast = false; f = speed; break;
            case '.': f = 16; break;
            case '|': f = 61; break;
            default: f = speed; }
            if (!fast) wait = f;
            continue;
        }
        counter++;
        if (!fast) wait = speed > 1 ? speed / 2 + 1 : counter & 1;
        if (at >= len - 1) wait = 2;
    }
}
void talk_update(void) {
    blink++;
    if (waiting) { if (pressed.a || pressed.b) waiting = false; return; }
    if (!ended) { if (held.a && blink > 20 && !kill) wait = 0; write_on(); if (ended && (choices || digits)) again(); if (!ended) return; blink = 0; return; }
    if (!talking) return;
    if (digits) { number_ask(); return; }
    if (choices) {
        int was = pick; if (pressed.d_down || pad_down) pick = (pick + 1) % choices; if (pressed.d_up || pad_up) pick = (pick + choices - 1) % choices;
        if (was != pick) se(SE_CURSOR); if (was != pick || blink % 10 == 0) again();
        if (pressed.a && talk_poor >> pick & 1) se(SE_NO); else if (pressed.a) { se(SE_OK); chosen = pick; talking = false; }
        if (pressed.b && cancel) { se(SE_BACK); chosen = cancel - 1; talking = false; }
    } else if (pressed.a || pressed.b) talking = false;
}
void talk_draw(void) {
    if (!talking) return;
    ui_draw();
    if ((waiting || (ended && !choices && !digits)) && blink % 40 < 20) arrow_draw(152, top + 72);
}
