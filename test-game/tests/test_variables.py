"""RM2k's variables: that the ROM computes them, compares them and saves them.

The ROM is asked about its far RAM, which is where they live, and about the
switches a branch by variable turned on. The case pages write them with
RM2k's own numbers: variable, operation (0 sets, 1 adds, 2 subtracts, 3
multiplies, 4 divides, 5 takes the modulo), class of the operand (0
constant, 1 another variable, 3 random, 4 an item, 6 a character, 7 other)
and two numbers. Each one turns 1401 on last, so a page that stopped
halfway is told apart from one that computed wrong.

It came from A Blurred Line's suite, in the ports, on 2026-11-22, where the
pages ran on its map 5 and two of the cases were that game's own: its
common event 45, which sets six variables past the word, and its actor
Kersh's weapon. Here the first is the same command written in a case, and
the second this game's Sword.
"""

from rm2k_snes_harness import engine

from play import load, playing

INSIDE, END = 1400, 1401


def ran(core, case):
    """The case, run to its end: the switch it turns on last, or a red that
    says it did not get there."""
    sess = playing(core, case)
    try:
        sess.until("the page's end", lambda: sess.switch(END), 300)
    except AssertionError:
        raise AssertionError("the page did not reach the end: the case tested nothing")
    return sess


def next_random(x):
    """The ROM's generator, a sixteen-bit xorshift —x ^= x << 7; x ^= x >> 9;
    x ^= x << 8—, seeded at reset with `engine.RANDOM_SEED`: no entropy, on
    purpose, so what a page draws can be frozen. It is the generator of the
    battle's model too, `rm2k-snes-battle`."""
    x ^= (x << 7) & 0xFFFF
    x ^= x >> 9
    x ^= (x << 8) & 0xFFFF
    return x


def test_the_operations_give_what_they_give_in_python(core):
    """Set, add, subtract with sign, copy from another and read the gold."""
    sess = ran(core, "variables")
    assert sess.variable(17) == 12
    assert sess.variable(39) == 12
    assert sess.variable(40) == -7, "the signed subtraction did not give -7"
    assert sess.variable(41) == 0, "the starting gold is zero"


def test_the_randomness_is_the_same_on_both_sides(core):
    """The ROM's first random number is the first of the xorshift from the
    same seed: if they drifted apart, the tests that compare a battle number
    by number would drift apart with it."""
    sess = ran(core, "variables")
    expected = next_random(engine.RANDOM_SEED) % 101
    assert sess.variable(21) == expected, (
        "the ROM drew %d and Python's xorshift %d" % (sess.variable(21), expected))


def test_the_branch_by_variable_decides(core):
    sess = ran(core, "variables")
    assert sess.switch(INSIDE), "var 17 is 12 and the >= 12 branch was not taken"


def test_the_unmet_branch_by_variable_does_not_run(core):
    """And the other half, which is the one that can break without anything
    noticing: until 2026-09-12 the `ConditionalBranch` by variable was
    **always** taken —`compare_var` left the answer in the flags and the
    `ply` that restores the cursor overwrote them—, and everything looked at
    the branch that is met. Seen red with that defect, in A Blurred Line."""
    sess = ran(core, "variables-branch-no")
    assert not sess.switch(INSIDE), (
        "var 17 is 12, the branch asked for >= 99, and it was taken anyway")


def test_the_variables_travel_in_the_save(core):
    """They are saved with the game and come back after the reset, which
    zeroes the WRAM before loading."""
    sess = playing(core, "variables-saved")
    try:
        sess.screen_up()
        sess.choose()
        assert sess.variable(17) == 12
        load(sess)
        assert sess.variable(17) == 12, "variable 17 did not come back from the SRAM"
        assert sess.variable(40) == -7
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


def test_the_place_on_screen_is_rm2ks(core):
    """`ControlVars` with a character's place on the screen —4 and 5 of
    class 6—, in pixels of **RM2k**'s screen, 320x240: the centre of its
    cell and its feet, minus where the view starts.

    On the plain, 200x200, the hero at (100, 100) is far from the edges, so
    RM2k's view follows them with its usual pan —nine cells to the left and
    seven up, liblcf's `kPanXDefault` and `kPanYDefault`— and starts at
    (1456, 1488): the hero is at (152, 128). On the meadow, which is the
    screen's size, the view stays at its corner: the hero at (10, 10) is at
    (168, 176), the elder at (10, 6), with a graphic, at (168, 112), and
    Chain 1 at (18, 1), with nothing to draw, at (296, 32)."""
    sess = ran(core, "screen-of-hero")
    read = [sess.variable(v) for v in (17, 39)]
    assert read == [152, 128], "the hero on the plain gave %s" % read
    sess = ran(core, "screen-of-events")
    read = [sess.variable(v) for v in (17, 39, 40, 41, 21, 25)]
    assert read == [168, 176, 168, 112, 296, 32], (
        "the hero, the elder and Chain 1 on the meadow gave %s" % read)


def test_putting_more_than_the_word_saturates(core):
    """999999, as "no cell", is what A Blurred Line's common event 45 sets
    six variables to. The ROM carries them in sixteen signed bits, so the
    compiler puts it at the word's ceiling: see the divergence
    `variables-saturate-at-16-bits` in the book."""
    sess = ran(core, "variables-past-the-word")
    for v in (177, 178, 179, 180, 183, 184):
        assert sess.variable(v) == 0x7FFF, (
            "variable %d was left at %d and should be at the ceiling"
            % (v, sess.variable(v)))


def test_a_random_range_wider_than_a_byte(core):
    """`ControlVars` random over any range of the word, as
    `Rand::GetRandomNumber(min, max)`. Five draws in a row: two wide ones
    —the second with its ends reversed, which RM2k swaps—, a negative one,
    the whole word, and a byte-wide one, which still goes through the
    hardware's divider. Each is `a + x mod (b - a + 1)` of the next step;
    the whole word, `x` itself."""
    sess = ran(core, "variables-random-wide")
    x, expected = engine.RANDOM_SEED, []
    for a, b in ((1000, 2500), (100, 500), (-300, -10), (-32768, 32767), (0, 100)):
        x = next_random(x)
        expected.append(a + x % (b - a + 1))
    read = [sess.variable(v) for v in (17, 39, 40, 41, 21)]
    assert read == expected, "the ROM drew %s and Python's xorshift %s" % (read, expected)


def rm2k_operation(left, operation, right):
    """easyrpg's `VarMult`, `VarDiv` and `VarMod`, clamped to the variable's
    range, which on the console is the signed word: C's division truncates
    toward zero and its remainder takes the dividend's sign; by zero, the
    division leaves the variable and the modulo gives 0."""
    if operation == 3:
        result = left * right
    elif right == 0:
        result = left if operation == 4 else 0
    else:
        quotient = abs(left) // abs(right)
        if (left < 0) != (right < 0):
            quotient = -quotient
        result = quotient if operation == 4 else left - quotient * right
    return max(-0x8000, min(0x7FFF, result))


# The page of `variables-arithmetic`: (variable, what it starts at, the
# operation, the operand). 40 and 80 take another variable: 41, which is
# -3, and 81, which is 7.
ARITHMETIC = (
    (17, 300, 3, 200), (39, -300, 3, 200), (173, 1000, 3, 1000),
    (123, -1000, 3, 1000), (84, 181, 3, 181), (82, -32768, 3, 1),
    (40, -12, 3, -3), (21, -7, 4, 2), (44, -7, 5, 2), (43, 7, 5, -2),
    (45, 17, 4, 0), (48, 17, 5, 0), (25, -32768, 4, -1), (79, 25000, 4, -3),
    (80, 1000, 5, 7),
)


def test_multiply_divide_and_modulo_are_rm2ks(core):
    """A product past the word on each side, with and without a high word,
    two that just fit, divisions and remainders of every sign, both by
    zero, -32768 / -1, and one of each by a variable; Python gives the
    numbers."""
    sess = ran(core, "variables-arithmetic")
    read = {v: sess.variable(v) for v, _, _, _ in ARITHMETIC}
    expected = {v: rm2k_operation(start, operation, operand)
                for v, start, operation, operand in ARITHMETIC}
    assert read == expected


def test_a_variable_from_an_item_count(core):
    """`ControlVars` from an item, `ControlVariables::Item`: how many the
    party carries, and how many its members have equipped, where 0 counts
    the empty slots, as RPG_RT does. The page carries thirteen Swords, adds
    the count to a 5, has the Hero equip one —which RM2k takes out of the
    bag— and counts again: twelve carried, one worn, and the Hero's other
    four slots empty."""
    sess = ran(core, "variables-item-count")
    read = [sess.variable(v) for v in (17, 39, 40, 41, 21)]
    assert read == [13, 18, 12, 1, 4]


def test_a_character_s_cell_on_the_map(core):
    """`ControlVars` with a character's map cell —1 and 2 of class 6—: the
    hero's, where the case's `Teleport` put them on the workshop, (22, 12),
    and the Mover's, event 1, after a `MoveEvent` walked him four cells down
    from (24, 9) and `ProceedWithMovement` waited for it: (24, 13), the live
    cell and not the one the map brings. It is what A Blurred Line's maps
    49, 52 and 54 read to follow the Lashe City car. The case puts 2210 at 1
    and goes there; the workshop's Director, event 4, has the page that
    asks for it, as a map's cutscene does. `ids-after-a-jump` names the
    Mover from the case itself, after the jump.

    Seen red in A Blurred Line, where these were `var-hero-x` and
    `var-event-and`: with `var_character_hero` reading the y for the x, and
    with `ev_pos_buf` read at the x's offset for the y."""
    sess = ran(core, "variables-cells")
    read = [sess.variable(v) for v in (2204, 2205, 2206, 2207)]
    assert read == [22, 12, 24, 13], (
        "the hero and the Mover after his route gave %s" % read)


def test_an_event_placed_by_variables(core):
    """`ChangeEventLocation` with the cell in two variables, the other
    branch of `CommandChangeEventLocation`, which A Blurred Line's stones
    minigame, on its map 11, needs: the Director's page for 2210 at 2 puts 18
    and 17 in 2201 and 2202 and only then moves the Still, event 2, from
    (16, 12). Seen red in
    A Blurred Line, as `place-var`, adding one to the y in `op_place_var`
    and reading the y's variable for the x."""
    sess = ran(core, "variables-place")
    # The ROM numbers a map's events from zero, in the order of their ids.
    still = 1
    assert sess.event(still) == (18, 17), (
        "the Still is at %s" % (sess.event(still),))


def test_ranges_of_switches_and_variables(core):
    """`ControlSwitches` and `ControlVars` over a range, each one opcode
    however long —`op_switch_range` and `op_var_range`—: switches 1941 to
    1950 on and 1943 to 1945 off again; variables 2173 to 2176 set to 7,
    2174 and 2175 added 2173's, and then the four added 2174's, which RM2k
    reads anew for each variable —`Game_Variables::WriteRangeVariable`—, so
    the ones past it add what it became. Ib's "Inherited Reset" turns
    switches 1 to 465 off and variables 1 to 91 to zero, and until
    2026-12-15 a range of variables did not compile, nor one of more than 64
    switches."""
    sess = ran(core, "variables-ranges")
    on = [n for n in range(1941, 1951) if sess.switch(n)]
    assert on == [1941, 1942, 1946, 1947, 1948, 1949, 1950], (
        "the switches on were %s" % on)
    read = [sess.variable(v) for v in range(2173, 2177)]
    assert read == [21, 28, 42, 35], "the variables gave %s" % read


def test_a_variable_another_one_points_to(core):
    """`ControlVars` into `V[V[n]]` and from it —the target `[2, n]` and
    the operand class 2—, which the console resolves turning the number in
    `n` into its slot (`var_slot_of`): 2177 holds 2179, so 2179 is set to
    41 and 2178 reads it back; then 2177 counts up to 2180, which gets 5
    added. The Longing Ribbon keeps its battles' bookkeeping so, with
    variable 13 as the pointer, and until 2026-12-15 none of it compiled."""
    sess = ran(core, "variables-pointed")
    read = [sess.variable(v) for v in range(2177, 2181)]
    assert read == [2180, 41, 41, 5], "the variables gave %s" % read


def test_the_id_of_the_event_at_a_cell(core):
    """`StoreEventID`, the id of the event at a cell into a variable
    —`CommandStoreEventID`—, after the case's jump to the workshop: the
    Still, event 2, at (16, 12); the Mover, event 1, at (24, 9); nobody, 0,
    at (3, 3); and by variables, 27 and 10, the Twin, event 5. The console
    knows its events by index, and the ids come in the opcode. Ib asks so
    whether a pushed statue stands on its switch, and until 2026-12-15 it
    did not compile."""
    sess = ran(core, "store-event-id")
    read = [sess.variable(v) for v in (2171, 2172, 2173, 2176)]
    assert read == [2, 1, 0, 5], "the ids read were %s" % read


def test_a_variable_only_a_pointer_reaches_is_kept(core):
    """2531 and 2532 are written and read only through 2529, and no page
    names them: `[events] kept_variables` gives them a slot, in RAM and in
    the save. The page sets 2531 to 77, and 2532 to -5 and adds 3; 2520 and
    2523 read them back through the pointer. Then the game is saved and,
    after the reset that clears the WRAM, loaded. Without the key what is
    written is lost, and both read 0."""
    sess = ran(core, "variables-kept")
    try:
        read = [sess.variable(v) for v in (2523, 2520)]
        assert read == [77, -2], "read through the pointer: %s" % read
        sess.screen_up()
        sess.choose()
        load(sess)
        read = [sess.variable(v) for v in (2531, 2532)]
        assert read == [77, -2], "after loading: %s" % read
    finally:
        sess.console.write_sram(0, bytes(len(sess.console.sram())))


def test_a_page_called_by_two_variables(core):
    """`CallEvent` with the event in a variable and its page in another,
    `[2, 2521, 2522]`, which the console resolves when it runs
    (`page_by_number`). On the workshop, whose ids go 1 to 7 and then 20,
    the Reckoner's: his page 2 —whose condition does not hold, as
    `CommandCallEvent` does not ask— reads his own cell into 2525, calls his
    page 1 the same way, which adds one to 2524, and goes on after it,
    copying it to 2526. Then the case calls page 1 itself, and what is not
    there, which does nothing: his page 3, his page 0 and -1, event 12,
    which the gap skips, 9999, and page 2 of the Called, who has one and is
    followed by another event's. The Longing Ribbon's fighters are events
    and their moves their pages, and until 2026-12-18 the calls were
    skipped."""
    sess = ran(core, "call-by-variable")
    read = [sess.variable(v) for v in (2523, 2524, 2525, 2526)]
    assert read == [1, 2, 18, 1], "the variables gave %s" % read


def test_an_event_that_is_not_there_is_nobody(core):
    """Every command that names an event, on event 12 of the workshop, which
    has none: RM2k's `GetCharacter` gives nobody and the command does
    nothing —the flash of a minute does not even wait—, its cell reads 0 and
    a branch on where it faces takes the `else`. Until 2026-12-18 the first
    three and the last two left the whole page out."""
    sess = ran(core, "nobody")
    read = [sess.variable(v) for v in (2527, 2528)]
    assert read == [0, 3], "the variables gave %s" % read
    assert sess.event(0) == (24, 9), "the Mover is at %s" % (sess.event(0),)


def test_an_event_named_after_a_jump_is_the_destination_s(core):
    """A page that jumps to another map and goes on there names that map's
    events by their ids **there**, as RM2k looks each one up on the map it
    is on —`Game_Interpreter::GetCharacter` asks `Game_Map::GetEvent`—: the
    case, a page of the meadow, jumps to the workshop, walks its event 1,
    the Mover, four cells down from (24, 9) and reads his cell into 2171
    and 2172, and calls page 2 of its event 4, the Director's, which places
    the Still at (18, 17) and ends the case. The meadow's event 1 is the
    Elder and its event 4 a chain with one page: until 2026-12-15 the
    compiler named them against the meadow's table, the Still walked
    instead and the call did nothing. The Longing Ribbon's start calls each
    scene's event so after a jump, and stayed in the black."""
    sess = ran(core, "ids-after-a-jump")
    read = [sess.variable(v) for v in (2171, 2172)]
    assert read == [24, 13], "the Mover after his route gave %s" % read
    mover, still = 0, 1
    assert sess.event(mover) == (24, 13), (
        "the Mover is at %s" % (sess.event(mover),))
    assert sess.event(still) == (18, 17), (
        "the Still is at %s" % (sess.event(still),))


def test_where_a_page_did_not_jump_the_events_are_its_own_map_s(core):
    """The workshop's Forker, event 21, jumps to the clearing in one arm of
    a branch, and in its `else`, where it is still at home, names the events
    of its own map: it places the Twin, event 5, at (26, 14) and reads his
    cell into 2540, its own row, 3, into 2541 —"this event"—, and calls the
    Reckoner's page, which adds one to 2524, copied to 2542. The clearing has
    no events. The compiler walked the page straight down, so past the
    `Teleport` every event was the clearing's: until 2026-12-18 the page was
    left out, and El Dorado's river bank moved another map's event."""
    sess = ran(core, "else-of-a-jump")
    read = [sess.variable(v) for v in (2540, 2541, 2542)]
    assert read == [26, 3, 1], "the variables gave %s" % read
    assert sess.event(4) == (26, 14), "the Twin is at %s" % (sess.event(4),)


def test_a_page_back_where_it_memorized_is_on_its_own_map(core):
    """The Forker's other arm: it memorizes where the hero is, jumps to the
    clearing, and goes back by a `RecallToLocation` of the same variables.
    Which map that is the compiler knows, since the page noted it itself, and
    the Twin it places there is its own map's: it was left out, as The
    Longing Ribbon's door to the balcony was."""
    sess = ran(core, "back-from-a-jump")
    read = [sess.variable(v) for v in (2543, 2544, 2540)]
    assert read == [4, 24, 25], "the variables gave %s" % read
    assert sess.event(4) == (25, 14), "the Twin is at %s" % (sess.event(4),)


def test_past_a_branch_that_jumped_the_page_is_on_its_own_map(core):
    """The workshop's Rounds, event 22: two branches one after another, each
    with its own switch. The first, which is off, jumps to the clearing, and
    the second places the Twin at (27, 14), reads his cell into 2547 and its
    own row, 4, into 2548, and calls the Reckoner's page, which adds one to
    2524, copied to 2549. Whoever gets to the second did not jump, and only
    the console knows: the compiler took the page for the clearing's, which
    has no events, and until 2026-12-18 left it out. So were skipped the
    blows of two of The Frozen World's monsters, calls to an event the other
    map does not have."""
    sess = ran(core, "case-after-a-jump")
    read = [sess.variable(v) for v in (2547, 2548, 2549)]
    assert read == [27, 4, 1], "the variables gave %s" % read
    assert sess.event(4) == (27, 14), "the Twin is at %s" % (sess.event(4),)
