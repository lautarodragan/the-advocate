/* The bytes of a saved game: what save.c writes and reads them with, and
 * nothing of the console, so that tests/box.c runs it on a PC.
 *
 * It goes in parts, each with a number and its length, and each run of zeros
 * counted. A part is looked for by its number, so their order says nothing:
 * one this engine does not know is passed over, and one that is not there, or
 * ends sooner than what is asked of it, leaves things as a new game has them.
 * So a part may grow at its end, and a new one be added, without another kind
 * of saved game. What a part already has stays where it is.
 *
 * Until 2026-12-27 there were no parts, only one thing after another, and
 * those still load: `parts` false. */
static uint8_t *bytes; static int room, full;        /* where they are, how many fit, and how many there are to read */
static int at_, end_, zeros, open_ = -1; static bool parts, bad; bool io_writing;
static void byte_(int b) { if (at_ < room) bytes[at_++] = b; else bad = true; }
static void zeros_out(void) { if (zeros) { byte_(0); byte_(zeros); zeros = 0; } }
static int next_(void) { if (at_ < end_) return bytes[at_++]; bad = true; return 0; }
void io(void *p, int n) {
    uint8_t *b = p;
    for (int i = 0; i < n; i++) {
        if (io_writing) { if (b[i]) { zeros_out(); byte_(b[i]); } else if (++zeros == 255) zeros_out(); continue; }
        if (zeros) { zeros--; b[i] = 0; continue; }
        if (parts && at_ >= end_) return;            /* it was saved before there was more */
        if (!(b[i] = next_())) { zeros = next_() - 1; if (zeros < 0) zeros = 0; }
    }
}
static void part_ends(void) { if (open_ >= 0) { zeros_out(); int n = at_ - open_ - 3; if (!bad) { bytes[open_ + 1] = n >> 8; bytes[open_ + 2] = n; } } open_ = -1; }
/* Begins one; reading, false if it is not there. */
static bool part(int k) {
    if (!parts) return true;
    if (io_writing) { part_ends(); open_ = at_; byte_(k); byte_(0); byte_(0); return true; }
    zeros = 0; for (int i = 0, n; i + 3 <= full; i += 3 + n) { n = bytes[i + 1] << 8 | bytes[i + 2]; if (bytes[i] == k && i + 3 + n <= full) { at_ = i + 3; end_ = at_ + n; return true; } }
    at_ = end_ = full; return false;
}
/* To write on `n` bytes, or to read the `n` there are. */
static void box_writes(uint8_t *b, int n, bool in_parts) { bytes = b; room = n; at_ = zeros = 0; open_ = -1; bad = false; parts = in_parts; io_writing = true; }
static int box_written(void) { part_ends(); zeros_out(); io_writing = false; return at_; }
static void box_reads(uint8_t *b, int n, bool in_parts) { bytes = b; full = end_ = n; at_ = zeros = 0; bad = false; parts = in_parts; io_writing = false; }
