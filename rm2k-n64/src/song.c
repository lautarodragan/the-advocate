/* The songs: a game's MIDI, played with the SoundFont's instruments, as RPG
 * Maker did with Windows' synthesizer. The console's 32
 * channels are shared with the noises: sound.c; the volumes and the pitch
 * are looked at a hundred times a second. */
#include "rm2k.h"
#include <math.h>
#define RECORDED 72000.f                             /* the fastest a recording is played: half again */
#define VOICES 32                                    /* all of them, but those a noise has; a recording takes the first two */
typedef struct { uint8_t lo, hi, vlo, vhi; uint16_t sample; int16_t root, atten; uint8_t excl, until; uint16_t pan; int16_t scale; uint16_t attack, hold, decay, sustain, release, pad; } zone_t;
typedef struct { uint32_t at, len, loop, rate; } sample_t;
typedef struct { uint32_t t; uint8_t what, a, b, pad; } note_t;
static const uint8_t *bank; static const uint16_t (*progs)[2]; static const zone_t *zones; static const sample_t *samples; static uint32_t rom;
static struct { uint8_t prog, vol, expr, pan, range, rpn, rpn_hi; bool pedal; int bend; } ch[16];
static struct { const zone_t *z; int c, key; float vel, freq, level, cb, from; int stage, ms; bool held; } v[VOICES];
static struct { uint32_t file, head[4]; int n, count, at, back; float ms, tempo, vol, fade, to; bool on, rec, looped; int side, wait; } s, kept, aside; static waveform_t rec; static bool rec_open; static char rec_name[24];   /* a recording: record.c, on the first two channels */
/* A song is read from the cartridge as it goes, so many notes at a time: a long
 * one takes a third of a megabyte. */
#define NOTES 128
static note_t *note(int i) { static note_t page[NOTES] __attribute__((aligned(16))); static uint32_t have; uint32_t at = s.file + 16 + i / NOTES * sizeof page; if (at != have) { data_cache_hit_invalidate(page, sizeof page); dma_read(page, at, sizeof page); have = at; } return &page[i % NOTES]; }
bool record_open(waveform_t *w, const char *name, bool loops); static float loud[1441], bow[1001];

extern bool noise_on(int i), channel_on(int c), channel_leaving(int c); extern void channel_cut(int c, int in), channel_play(int c, const waveform_t *w, float freq, float l, float r, bool whole), channel_vol(int c, float l, float r), channel_freq(int c, float freq);   /* sound.c's */
#define GOES 5                                       /* steps for a song to go when another comes in its place, or none */
extern void read_ram(void *ctx, samplebuffer_t *sb, int pos, int n, bool seek); extern const void *keep_start(uint32_t at, int n); static const uint8_t *bank_ram;   /* keep.c */
extern void read_rom(void *ctx, samplebuffer_t *sb, int pos, int n, bool seek);
void song_init(void) {
    int size; bank = load("bank.bin", 0, &size); const uint32_t *h = (const uint32_t *)bank; progs = (const void *)(bank + h[0]); zones = (const void *)(bank + h[1]); samples = (const void *)(bank + h[2]); rom = dfs_rom_addr("samples.raw") & 0x1fffffff; bank_ram = keep_start(rom, dfs_rom_size("samples.raw"));
    for (int i = 0; i <= 1440; i++) loud[i] = powf(10, -i / 200.f); for (int i = 0; i <= 1000; i++) bow[i] = sinf(i * (float)M_PI / 2000);
    for (int i = 0; i < VOICES; i++) mixer_ch_set_limits(i, 16, i < 2 ? RECORDED : 48000, 0);
}
static bool quiet(void) { bool any = false; for (int i = 0; i < VOICES; i++) if (v[i].z) { channel_cut(i, GOES); v[i].z = NULL; any = true; } return any; }
static void reset(void) { for (int i = 0; i < 16; i++) { ch[i].prog = 0; ch[i].vol = 100; ch[i].expr = 127; ch[i].pan = 64; ch[i].range = 2; ch[i].rpn = ch[i].rpn_hi = 127; ch[i].pedal = false; ch[i].bend = 0; } }
static float pitch(int i) { const zone_t *z = v[i].z; float c = (v[i].key * 100 - z->root) * (z->scale / 100.f) + ch[v[i].c].bend * ch[v[i].c].range * 100 / 8192.f; return MIN(48000.f, v[i].freq * exp2f(c / 1200)); }
/* Where the game puts the whole song: 0 left, 100 right. Each song starts in the middle. */
void song_side(int balance) { s.side = MAX(0, MIN(100, balance)); }
static float left_(void) { return MIN(1.f, (100 - s.side) / 50.f); } static float right_(void) { return MIN(1.f, s.side / 50.f); }
static void voice_vol(int i) {
    int c = v[i].c; float g = ch[c].vol / 127.f * (ch[c].expr / 127.f); g = g * g * v[i].vel * s.vol * v[i].level * .26f; int p = MAX(0, MIN(1000, v[i].z->pan + (ch[c].pan - 64) * 500 / 64)); channel_vol(i, g * bow[1000 - p] * left_(), g * bow[p] * right_());
}
static void release(int i) { if (v[i].stage < 4) { v[i].stage = 4; v[i].ms = 0; } }
int stolen, most_voices;
/* How much a voice would be missed: one that is let go gives way first, then the faintest; one still rising counts as risen; the drums, twice. */
static float missed(int i) { if (!v[i].z) return channel_leaving(i) ? -.5f : -1; float l = (v[i].stage == 0 ? 1 : v[i].level) * v[i].vel * ch[v[i].c].vol * ch[v[i].c].expr / 16129.f; return (v[i].stage == 4 ? l * .1f : l) * (v[i].c == 9 ? 2 : 1); }
/* A channel for a noise: a free one, or the song's least missed. -1 with a recording and nothing else. */
int song_give(void) {
    int best = -1; float low = 1e9; for (int i = VOICES - 1; i >= 0; i--) { if (noise_on(i) || (rec_open && i < 2)) continue; float w = missed(i); if (w < low) { low = w; best = i; } }
    if (best >= 0) { channel_cut(best, 1); v[best].z = NULL; } return best;
}
static void note_on(int c, int key, int vel) {
    const uint16_t *p = progs[c == 9 ? 128 + ch[c].prog : ch[c].prog]; if (!p[1] && c == 9) p = progs[128]; if (!p[1]) p = progs[0];
    for (int i = 0; i < VOICES; i++) if (v[i].z && v[i].c == c && v[i].key == key) { v[i].held = false; release(i); }   /* the same key again lets go of the one before, pedal or not */
    for (int k = p[0]; k < p[0] + p[1]; k++) {
        const zone_t *z = &zones[k]; if (key < z->lo || key > z->hi || vel < z->vlo || vel > z->vhi) continue;
        if (z->excl) for (int i = 0; i < VOICES; i++) if (v[i].z && v[i].c == c && v[i].z->excl == z->excl) { channel_cut(i, 1); v[i].z = NULL; }
        int best = -1; float low = 1e9; for (int i = 0; i < VOICES; i++) { if (noise_on(i)) continue; float w = missed(i); if (w < low) { low = w; best = i; } }
        if (best < 0) return;
        if (low >= 0) stolen++; int i = best; const sample_t *m = &samples[z->sample]; waveform_t w = {.name = "note", .bits = 16, .channels = 1, .frequency = m->rate, .len = m->len, .loop_len = m->loop, .read = bank_ram ? read_ram : read_rom, .ctx = bank_ram ? (void *)(bank_ram + m->at) : (void *)(rom + m->at)};
        v[i].z = z; v[i].c = c; v[i].key = key; v[i].vel = vel * vel / 16129.f * loud[MAX(0, MIN(1440, z->atten * 2 / 5))]; v[i].freq = m->rate; v[i].cb = 0; v[i].ms = 0; v[i].held = true; v[i].stage = z->attack > 5 ? 0 : 1; v[i].level = z->attack > 5 ? 0 : 1;
        channel_play(i, &w, pitch(i), 0, 0, true); voice_vol(i);
    }
}
static void event(const note_t *e) {
    int c = e->what & 15, k = e->what >> 4;
    switch (k) {
    case 9: note_on(c, e->a, e->b); break;
    case 8: for (int i = 0; i < VOICES; i++) if (v[i].z && v[i].c == c && v[i].key == e->a && v[i].held) { v[i].held = false; if (!ch[c].pedal) release(i); } break;
    case 12: ch[c].prog = e->a; break;
    case 14: ch[c].bend = (e->a << 7 | e->b) - 8192; for (int i = 0; i < VOICES; i++) if (v[i].z && v[i].c == c) channel_freq(i, pitch(i)); break;
    case 11: switch (e->a) {
        case 7: ch[c].vol = e->b; break; case 10: ch[c].pan = e->b; break; case 11: ch[c].expr = e->b; break;
        case 6: if (ch[c].rpn == 0 && ch[c].rpn_hi == 0) ch[c].range = e->b; break; case 100: ch[c].rpn = e->b; break; case 101: ch[c].rpn_hi = e->b; break;
        case 64: ch[c].pedal = e->b >= 64; if (!ch[c].pedal) for (int i = 0; i < VOICES; i++) if (v[i].z && v[i].c == c && !v[i].held) release(i); break;
        case 121: ch[c].expr = 127; ch[c].bend = 0; ch[c].pedal = false; break;
        case 120: case 123: for (int i = 0; i < VOICES; i++) if (v[i].z && v[i].c == c) release(i); break; }
    }
}
static void envelope(int i, int ms) {
    const zone_t *z = v[i].z; v[i].ms += ms;
    switch (v[i].stage) {
    case 0: v[i].level = MIN(1.f, v[i].ms / (float)z->attack); if (v[i].ms >= z->attack) { v[i].stage = 1; v[i].ms = 0; } return;
    case 1: v[i].level = 1; if (v[i].ms >= z->hold) { v[i].stage = 2; v[i].ms = 0; } return;
    case 2: v[i].cb = z->decay ? v[i].ms * 1000.f / z->decay : z->sustain; if (v[i].cb >= z->sustain) { v[i].cb = z->sustain; v[i].stage = 3; } break;
    case 3: break;
    case 4: v[i].cb += ms * 1000.f / MAX(10, z->release); break;
    }
    if (v[i].cb >= 960) { channel_cut(i, 1); v[i].z = NULL; return; } v[i].level = loud[(int)v[i].cb];
}
static void stop(void) { bool any = quiet(); if (rec_open) { channel_cut(0, GOES); rec_open = false; any = true; } s.on = s.rec = false; if (any) s.wait = GOES; }
extern void song_room(void);
static bool open_song(int n) {
    char name[16]; stop(); s.n = n; if (n < 0) return false;
    snprintf(name, sizeof name, "song%03d.bin", n); s.file = dfs_rom_addr(name) & 0x1fffffff;
    if (!s.file) {                                   /* a recording, over and over */
snprintf(rec_name, sizeof rec_name, "song%03d.rec", n); song_room(); if (!record_open(&rec, rec_name, true)) return false;
        channel_play(0, &rec, rec.frequency, 0, 0, false); rec_open = s.rec = s.on = true; return true; }
    s.looped = false; { static uint32_t h[4] __attribute__((aligned(16))); data_cache_hit_invalidate(h, sizeof h); dma_read(h, s.file, sizeof h); memcpy(s.head, h, sizeof h); } s.count = s.head[0]; s.back = s.head[1]; s.at = 0; s.ms = 0; s.on = s.count > 0; reset(); return true;
}
void song_play(int n, int volume, int tempo, int fadein) {
    float vol = volume / 100.f; s.side = 50;
    if (n < 0) { stop(); s.n = -1; return; }
    if (n != s.n || !s.on) if (!open_song(n)) return;
    s.tempo = tempo / 100.f; s.to = vol; if (s.rec) channel_freq(0, MIN(RECORDED, rec.frequency * s.tempo)); if (fadein > 0) { s.vol = 0; s.fade = vol / fadein; } else { s.vol = vol; s.fade = 0; }
}
/* A movie's sound, once, in the place of the song; and with none, the song again. */
void song_film(const char *name) {
    static int was; static float vol, tempo; static bool on; if (name) { was = s.n; vol = s.to; tempo = s.tempo; on = s.on; stop(); s.n = -1; song_room(); if (!record_open(&rec, name, false)) return; channel_play(0, &rec, rec.frequency, .5f, .5f, false); rec_open = true; return; }
    stop(); s.n = -1; if (on) song_play(was, vol * 100, tempo * 100, 0);
}
void song_fade(int ms) { s.to = 0; s.fade = -s.vol / MAX(1, ms); }
/* The game keeps one, and a fight or a night at the inn puts one aside: they are
 * two, or the fight would take the game's. One going out is none; and to go back
 * to none is silence. */
void song_keep(void) { kept = s; if (s.fade < 0) kept.on = false; }
void song_aside(void) { aside = s; if (s.fade < 0) aside.on = false; }
static void back_to(typeof(s) kept) { if (!kept.on) { song_play(-1, 0, 100, 0); return; }
#ifdef LOG
    debugf("KEPT song %d at %d ms, now %d at %d\n", kept.n, (int)kept.ms, s.n, (int)s.ms);
#endif
    float ms = kept.ms; int at = kept.at; int n = kept.n; bool goes_on = s.on && s.n == n && s.fade >= 0; song_play(n, kept.to * 100, kept.tempo * 100, 0); s.side = kept.side; 
#ifdef LOG
    if (goes_on) debugf("  and goes on at %d\n", (int)s.ms);
#endif
    if (goes_on) return;   /* the same one all along: it was never cut */
    if (!s.rec && at < s.count) { for (int i = 0; i < at; i++) { const note_t *e = note(i); if (e->what >> 4 != 9 && e->what >> 4 != 8) event(e); } s.at = at; s.ms = ms; } }
void song_kept(void) { back_to(kept); }
void song_back(void) { back_to(aside); }
void song_io(void) { int16_t n = kept.on ? kept.n + 1 : 0, to = kept.to * 100 + .5f, tempo = kept.tempo * 100 + .5f; IO(n); IO(to); IO(tempo); if (!io_writing) { memset(&kept, 0, sizeof kept); if (n > 0) { kept.on = true; kept.n = n - 1; kept.to = to / 100.f; kept.tempo = tempo / 100.f; kept.side = 50; } } }
void song_update(void) {                             /* ten milliseconds */
    if (s.wait > 0) { s.wait--; return; }            /* for the one before to go */
    if (!s.on) return;
    if (s.fade) { s.vol += s.fade * 10; if (s.fade > 0 ? s.vol >= s.to : s.vol <= .001f) { s.vol = s.to; s.fade = 0; if (s.vol <= 0) { stop(); s.n = -1; return; } } }
    if (s.rec) { channel_vol(0, s.vol * .5f * left_(), s.vol * .5f * right_()); return; }
    extern float song_step; s.ms += song_step * s.tempo;
    while (s.at < s.count && note(s.at)->t <= s.ms) event(note(s.at++));
    if (s.at >= s.count && s.ms >= s.head[2]) { s.looped = true; s.at = s.back < s.count ? s.back : 0; s.ms = s.at ? s.head[3] : 0; for (int i = 0; i < VOICES; i++) if (v[i].z) release(i); }
    int sounding = 0; for (int i = 0; i < VOICES; i++) sounding += v[i].z != NULL; most_voices = MAX(most_voices, sounding);
    for (int i = 0; i < VOICES; i++) if (v[i].z) { if (!channel_on(i)) { v[i].z = NULL; continue; } envelope(i, 10); if (v[i].z) voice_vol(i); }
}
bool song_once(void) { return !s.on || s.looped; }    /* it got to its end */
int song_voices(void) { int n = 0; for (int i = 0; i < VOICES; i++) n += v[i].z != NULL; return n; }
bool song_now(int *n, int *volume, int *tempo) { *n = s.n; *volume = s.to * 100 + .5f; *tempo = s.tempo * 100 + .5f; return s.on && !(s.fade < 0); }
