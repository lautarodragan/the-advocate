/* The noises: eight at once, straight from the cartridge, not compressed: see
 * the sounds in pack.py. They take
 * the channels the song would miss least: song.c. */
#include "rm2k.h"
#define VOICES 8
#define MASTER .4f                                    /* what it is mixed at: see `level` */
#define CHANNELS 32
#define SONG_STEP 320                                 /* samples between two looks at the song; even, as the mixer wants them */
/* A channel of the mixer, as the songs and the noises use it. What sounds is
 * never cut: a wave that stops half way up is a pop, as loud as the wave. It is
 * turned down first, for a step or some, and what is to sound next in its
 * channel waits for that. And a note or a noise starts whole, and not in the few
 * milliseconds the mixer takes; a recording does take them, for many begin half
 * way up. */
static struct { waveform_t w[2]; int turn, leaving, of; bool next, whole; uint32_t seen; float freq, l, r, from_l, from_r; } way[CHANNELS]; static uint32_t steps;
static bool other_half(int c) { return c == 1 && mixer_ch_playing(0) && way[0].w[way[0].turn].channels == 2; }   /* of a recording's two sides */
static bool sounds(int c) { return !other_half(c) && mixer_ch_playing(c); }
bool channel_leaving(int c) { return way[c].leaving || other_half(c); }
bool channel_on(int c) { return way[c].next || (!way[c].leaving && sounds(c)); }
static void start(int c) {
    if (channel_leaving(c) || (way[c].w[!way[c].turn].channels == 2 && (way[c + 1].leaving || mixer_ch_playing(c + 1)))) return;
    way[c].next = false; way[c].turn ^= 1; mixer_ch_play(c, &way[c].w[way[c].turn]); mixer_ch_set_freq(c, way[c].freq); mixer_ch_set_vol(c, way[c].l, way[c].r); if (way[c].whole) mixer_ch_at_once(c);
}
static void fade_step(int c) { float k = (way[c].leaving - 1) / (float)way[c].of; way[c].seen = steps; mixer_ch_set_vol(c, way[c].from_l * k, way[c].from_r * k); }
void channel_cut(int c, int in) { way[c].next = false; if (way[c].leaving || !sounds(c)) return; way[c].leaving = way[c].of = in; way[c].from_l = way[c].l; way[c].from_r = way[c].r; fade_step(c); }
void channel_play(int c, const waveform_t *w, float freq, float l, float r, bool whole) { channel_cut(c, 1); way[c].whole = whole; way[c].w[!way[c].turn] = *w; way[c].next = true; way[c].freq = freq; way[c].l = l; way[c].r = r; start(c); }
void channel_vol(int c, float l, float r) { if (way[c].leaving && !way[c].next) return; way[c].l = l; way[c].r = r; if (!way[c].next) mixer_ch_set_vol(c, l, r); }
void channel_freq(int c, float freq) { way[c].freq = freq; if (!way[c].next && !way[c].leaving) mixer_ch_set_freq(c, freq); }
static void channels_step(void) {
    for (int c = 0; c < CHANNELS; c++) if (way[c].leaving && way[c].seen != steps) { if (--way[c].leaving) fade_step(c); else mixer_ch_stop(c); }
    for (int c = 0; c < CHANNELS; c++) if (way[c].next) start(c);
}
float song_step = 10;                                 /* and how many milliseconds they are */
const system_t *sys; noise_t sys_music[8]; void sys_music_reset(void) { memcpy(sys_music, sys->music, sizeof sys_music); } static const uint32_t (*snd)[2]; static uint32_t rom; static int n_snd; static uint32_t since[VOICES], turn; static bool ready; static int on[VOICES] = {-1, -1, -1, -1, -1, -1, -1, -1}; extern int song_give(void);
bool noise_on(int c) { for (int i = 0; i < VOICES; i++) if (on[i] == c) { if (channel_on(c)) return true; on[i] = -1; } return false; }
static void hush(int i) { if (on[i] >= 0) { if (noise_on(on[i])) channel_cut(on[i], 1); on[i] = -1; } }
void song_room(void) { for (int i = 0; i < VOICES; i++) if (on[i] == 0 || on[i] == 1) hush(i); }   /* the first two channels, for a recording */
/* 16-bit samples from the cartridge at `ctx` into the mixer's own memory. */
void read_rom(void *ctx, samplebuffer_t *sb, int pos, int n, bool seek) { uint8_t *to = samplebuffer_append(sb, n); dma_read(to, (uint32_t)ctx + pos * 2, n * 2); }
/* And from what keep.c has in memory. */
void read_ram(void *ctx, samplebuffer_t *sb, int pos, int n, bool seek) { uint8_t *to = samplebuffer_append(sb, n); memcpy(to, (const uint8_t *)ctx + pos * 2, n * 2); }
bool channel_reads(const void *p) { for (int c = 0; c < CHANNELS; c++) for (int k = 0; k < 2; k++) if (way[c].w[k].ctx == p && (way[c].next || way[c].leaving || channel_on(c))) return true; return false; }
int sounds_all(void) { return n_snd; } int sound_size(int n) { return snd[n][1] * 2; } uint32_t sound_at(int n) { return rom + snd[n][0]; }
extern const void *keep_noise(int n);
#ifndef SOUND_AHEAD
#define SOUND_AHEAD 4                                /* of a 25th of a second each: what is ready to be heard, and so how late a noise is */
#endif
void sound_init(void) {
    int n; sys = load("system.bin", 0, &n); sys_music_reset(); snd = load("sounds.bin", 0, &n); n_snd = n / 8; rom = dfs_rom_addr("sounds.raw") & 0x1fffffff; audio_init(32000, SOUND_AHEAD); mixer_init(CHANNELS); song_step = SONG_STEP * 1000.f / audio_get_frequency(); extern void song_init(void); song_init();   /* now: a channel's limits cannot change once it plays */
    mixer_set_vol(MASTER); ready = true;
}
void sound_play(int n, int volume, int tempo, int balance) {
    if (n < 0 || n >= n_snd || volume <= 0) return;
#ifdef PLAY
    extern volatile int play_heard[65]; play_heard[1 + (play_heard[0]++ & 63)] = n;
#endif
    int v = 0; for (int i = 0; i < VOICES; i++) { if (on[i] < 0 || !noise_on(on[i])) { v = i; break; } if (since[i] < since[v]) v = i; }
    hush(v); int c = song_give(); if (c < 0) return; on[v] = c; tempo = tempo <= 0 ? 100 : MIN(tempo, 140);
    waveform_t w = {.name = "noise", .bits = 16, .channels = 1, .frequency = 22050.f * tempo / 100, .len = snd[n][1], .read = read_rom, .ctx = (void *)(rom + snd[n][0])}; const void *kept = keep_noise(n); if (kept) { w.read = read_ram; w.ctx = (void *)kept; } since[v] = ++turn;
    float g = MIN(100, volume) / 100.f * .35f; channel_play(c, &w, w.frequency, g * MIN(1.f, (100 - balance) / 50.f), g * MIN(1.f, balance / 50.f), true);
}
/* One of a route, an animation or a skill, with its own volume, tempo and side. */
static const struct { int16_t n; uint8_t volume, tempo, balance, pad; } *all; static int many; static void noises_open(void) { if (!all) { int size; all = load("noises.bin", 0, &size); many = size / 6; } }
int noise_sound(int n) { noises_open(); return all && n >= 0 && n < many ? all[n].n : -1; }
void noise_play(int n) {
    noises_open();
    if (all && n >= 0 && n < many) sound_play(all[n].n, all[n].volume, all[n].tempo, all[n].balance);
}
void se(int k) { sound_play(sys->se[k].n, sys->se[k].volume, sys->se[k].tempo, 50); }
void sound_stop(void) { for (int i = 0; i < VOICES; i++) hush(i); }
/* The mixer cuts what goes past the top, and cut sound is a crackle. So it mixes
 * at a fifth of the level, where a room full of explosions fits, and this brings
 * it up, to what the songs and the noises have in their files: any lower, and
 * the television's own hiss is what is heard. A hundredth of a second that
 * would go past the top is turned down, and as the one before is kept until
 * this one is known, it goes down along that one: a level that drops at once
 * is a click. It comes back little by little. Not much lower than a fifth: what
 * is lost under the last bit is a grain in all that is soft. */
#define UP (5 << 12)
#define TOP 32000
bool mono;                                           /* the Settings': both sides sound the same, the half of each */
static uint32_t held_back[SONG_STEP]; int sound_low;   /* how many steps were turned down */
static void level(uint32_t *w) {
    static int from = UP, fits = UP; int most = 1;
    if (mono) for (int i = 0; i < SONG_STEP; i++) { uint32_t v = w[i]; int m = (((int32_t)v >> 16) + (int16_t)v) >> 1; w[i] = (uint32_t)m << 16 | (m & 0xffff); }
    for (int i = 0; i < SONG_STEP; i++) { uint32_t v = w[i]; int l = (int32_t)v >> 16, r = (int16_t)v; most = MAX(most, MAX(abs(l), abs(r))); }
    int mine = MIN(UP, (TOP << 12) / most), to = MIN(MIN(fits, mine), from + (UP >> 5));   /* where the two meet, neither goes past */
    for (int i = 0; i < SONG_STEP; i++) { uint32_t v = held_back[i]; held_back[i] = w[i]; int g = from + (to - from) * i / SONG_STEP, l = ((int32_t)v >> 16) * g >> 12, r = (int16_t)v * g >> 12; w[i] = (uint32_t)l << 16 | (r & 0xffff); }
    sound_low += to < UP; from = to; fits = mine;
}
float sound_ms;
/* For the numbers on the screen: how many times the console was left with
 * nothing to play, the longest it was not looked after, and where.
 * An emulator may be faster than the console. */
int sound_dry, sound_wait, sound_wait_map, sound_dry_map;
static uint32_t last; static bool plays;             /* `last`: when it was given all it takes */
static void watch(uint32_t now) {
    int ms = plays ? TICKS_TO_US(TICKS_DISTANCE(last, now)) / 1000 : 0; bool busy = *(volatile uint32_t *)0xa450000c & 1u << 30;   /* AI_STATUS */
    if (plays && !busy) { sound_dry++; sound_dry_map = map ? map->id : 0; } if (ms > sound_wait) { sound_wait = ms; sound_wait_map = map ? map->id : 0; } plays = true;
}
void sound_update(void) {
    static bool inside; if (!ready || inside) return; inside = true; uint32_t t = get_ticks(); watch(t); int n = audio_get_buffer_length();
    static uint32_t made[SONG_STEP] __attribute__((aligned(16))); static int left;   /* the console's buffer is not a whole number of steps */
    while (audio_can_write()) {
        uint32_t *to = (uint32_t *)audio_write_begin();
        for (int i = 0; i < n;) { if (!left) { channels_step(); song_update(); data_cache_hit_invalidate(made, sizeof made); mixer_poll((short *)made, SONG_STEP); steps++; data_cache_hit_invalidate(made, sizeof made); level(made); left = SONG_STEP; } int k = MIN(left, n - i); memcpy(to + i, made + SONG_STEP - left, k * 4); i += k; left -= k; }
        audio_write_end();
    }
    sound_ms = sound_ms * .95f + .05f * TICKS_TO_US(TICKS_DISTANCE(t, get_ticks())) / 1000.f; last = get_ticks(); inside = false;
}
