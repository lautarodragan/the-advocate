/* The noises: eight at once, straight from the cartridge, not compressed: see
 * the sounds in pack.py. They take
 * the channels the song would miss least: song.c. */
#include "rm2k.h"
#define VOICES 8
#define MASTER .2f                                    /* what it is mixed at: see `level` */
#define CHANNELS 32
#define SONG_STEP 320                                 /* samples between two looks at the song; even, as the mixer wants them */
float song_step = 10;                                 /* and how many milliseconds they are */
const system_t *sys; noise_t sys_music[8]; void sys_music_reset(void) { memcpy(sys_music, sys->music, sizeof sys_music); } static const uint32_t (*snd)[2]; static uint32_t rom; static int n_snd; static waveform_t wave[VOICES][2]; static uint8_t turn_of[VOICES]; static uint32_t since[VOICES], turn; static int on[VOICES] = {-1, -1, -1, -1, -1, -1, -1, -1}; extern int song_give(void);
bool noise_on(int c) { for (int i = 0; i < VOICES; i++) if (on[i] == c) { if (mixer_ch_playing(c)) return true; on[i] = -1; } return false; }
static void hush(int i) { if (on[i] >= 0) { if (noise_on(on[i])) mixer_ch_stop(on[i]); on[i] = -1; } }
void song_room(void) { for (int i = 0; i < VOICES; i++) if (on[i] == 0 || on[i] == 1) hush(i); }   /* the first two channels, for a recording */
/* 16-bit samples from the cartridge at `ctx` into the mixer's own memory. */
void read_rom(void *ctx, samplebuffer_t *sb, int pos, int n, bool seek) { uint8_t *to = samplebuffer_append(sb, n); dma_read(to, (uint32_t)ctx + pos * 2, n * 2); }
void sound_init(void) {
    int n; sys = load("system.bin", 0, &n); sys_music_reset(); snd = load("sounds.bin", 0, &n); n_snd = n / 8; rom = dfs_rom_addr("sounds.raw") & 0x1fffffff; audio_init(32000, 4); mixer_init(CHANNELS); song_step = SONG_STEP * 1000.f / audio_get_frequency(); extern void song_init(void); song_init();   /* now: a channel's limits cannot change once it plays */
    mixer_set_vol(MASTER);
}
void sound_play(int n, int volume, int tempo, int balance) {
    if (n < 0 || n >= n_snd || volume <= 0) return;
#ifdef PLAY
    extern volatile int play_heard[65]; play_heard[1 + (play_heard[0]++ & 63)] = n;
#endif
    int v = 0; for (int i = 0; i < VOICES; i++) { if (on[i] < 0 || !noise_on(on[i])) { v = i; break; } if (since[i] < since[v]) v = i; }
    hush(v); int c = song_give(); if (c < 0) return; on[v] = c; waveform_t *w = &wave[v][turn_of[v] ^= 1]; tempo = tempo <= 0 ? 100 : MIN(tempo, 140);
    *w = (waveform_t){.name = "noise", .bits = 16, .channels = 1, .frequency = 22050.f * tempo / 100, .len = snd[n][1], .read = read_rom, .ctx = (void *)(rom + snd[n][0])}; since[v] = ++turn;
    float g = MIN(100, volume) / 100.f * .5f; mixer_ch_set_vol(c, g * MIN(1.f, (100 - balance) / 50.f), g * MIN(1.f, balance / 50.f)); mixer_ch_play(c, w); mixer_ch_set_freq(c, w->frequency);
}
/* One of a route, an animation or a skill, with its own volume, tempo and side. */
void noise_play(int n) {
    static const struct { int16_t n; uint8_t volume, tempo, balance, pad; } *all; static int many; if (!all) { int size; all = load("noises.bin", 0, &size); many = size / 6; }
    if (all && n >= 0 && n < many) sound_play(all[n].n, all[n].volume, all[n].tempo, all[n].balance);
}
void se(int k) { sound_play(sys->se[k].n, sys->se[k].volume, sys->se[k].tempo, 50); }
void sound_stop(void) { for (int i = 0; i < VOICES; i++) hush(i); }
/* The mixer cuts what goes past the top, and cut sound is a crackle. So it mixes
 * at a third of the level, where a room full of explosions fits, and this brings
 * it up: when a hundredth of a second would go past the top it is turned down
 * first, at once, and comes back little by little. */
#define UP (3 << 12)                                  /* to what the level was: .6 */
#define TOP 31000
bool mono;                                           /* the Settings': both sides sound the same, the half of each */
static void level(short *b, int n) {
    static int now = UP; int most = 0; uint32_t *w = (uint32_t *)b;
    if (mono) for (int i = 0; i < n; i++) { uint32_t v = w[i]; int m = (((int32_t)v >> 16) + (int16_t)v) >> 1; w[i] = (uint32_t)m << 16 | (m & 0xffff); }
    for (int i = 0; i < n; i++) { uint32_t v = w[i]; int l = (int32_t)v >> 16, r = (int16_t)v; most = MAX(most, MAX(abs(l), abs(r))); }
    int to = most * (UP >> 4) > TOP << 8 ? (TOP << 12) / most : UP, from = MIN(now, to), next = MIN(to, from + (UP >> 5));
    for (int i = 0; i < n; i++) { uint32_t v = w[i]; int g = from + (next - from) * i / n, l = ((int32_t)v >> 16) * g >> 12, r = (int16_t)v * g >> 12; w[i] = (uint32_t)l << 16 | (r & 0xffff); }
    now = next;
}
float sound_ms; static int until;                       /* samples left until the song's next hundredth of a second */
void sound_update(void) {
    uint32_t t = get_ticks(); int n = audio_get_buffer_length();
    while (audio_can_write()) { short *b = audio_write_begin(); for (int i = 0; i < n;) { if (!until) { song_update(); until = SONG_STEP; } int k = MIN(until, n - i); mixer_poll(b + 2 * i, k); level(b + 2 * i, k); i += k; until -= k; } audio_write_end(); }
    sound_ms = sound_ms * .95f + .05f * TICKS_TO_US(TICKS_DISTANCE(t, get_ticks())) / 1000.f;
}
