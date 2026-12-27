/* box.h on a PC: what is saved is read, and what was saved by an engine that knew more or less. tests/test_n64_save.py builds and runs it. */
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include "../src/box.h"
#define IO(x) io(&(x), sizeof(x))
static uint8_t b[400];
int main(void) {
    int a = 7, c = -1; uint8_t many[600] = {0}, back[600]; many[3] = 5; many[300] = 9; many[599] = 1;
    box_writes(b, sizeof b, true); part(1); IO(a); part(9); IO(many); part(2); IO(c); int n = box_written(); assert(!bad && n < 60);
    /* In another order, each its own. */
    a = c = 0; memset(back, 3, sizeof back); box_reads(b, n, true); assert(part(2)); IO(c); assert(part(9)); IO(back); assert(part(1)); IO(a); assert(a == 7 && c == -1 && !memcmp(many, back, sizeof many) && !bad);
    /* One that is not there leaves what there was, and so does what a part had not yet. */
    a = 55; assert(!part(4)); IO(a); assert(a == 55 && !bad);
    struct { int old, new_, more[90]; } grown = {0, 66, {[89] = 77}}; assert(part(2)); IO(grown); assert(grown.old == -1 && grown.new_ == 66 && grown.more[89] == 77 && !bad);
    /* A part ends where it ends, though its last bytes are zeros and the next begins with more. */
    int z = 0, y = 0; box_writes(b, sizeof b, true); part(1); IO(z); part(2); IO(y); n = box_written(); box_reads(b, n, true); z = y = 9; int w = 8; part(1); IO(z); IO(w); part(2); IO(y); assert(!z && !y && w == 8);
    /* Too much says so. */
    memset(back, 1, sizeof back); box_writes(b, sizeof b, true); part(1); IO(back); box_written(); assert(bad);
    /* The kinds without parts: one thing after another, and zeros past the end. */
    a = 7; box_writes(b, sizeof b, false); IO(a); IO(many); n = box_written(); a = 0; box_reads(b, n, false); assert(part(1)); IO(a); IO(back); assert(a == 7 && !memcmp(many, back, sizeof many) && !bad); IO(c); assert(!c && bad);
    /* A length that says more than there is. */
    uint8_t broken[] = {1, 0, 200, 4}; box_reads(broken, sizeof broken, true); assert(!part(1));
    puts("sound");
}
