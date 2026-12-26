"""The shop's party window, `Window_ShopParty`: who greys out and where the
arrows point, at the outfitter's.

What RM2k does, easyrpg's `Window_ShopParty`: in the buy list, each party
member walks, facing down, if they can equip the ware under the cursor
and stands still in grey if they cannot; and beside each one who can, an
arrow up, down or level by `CmpEquip` —the four parameters added up, as
they are against with the ware in its slot— or the System's "E" if they
wear it already. See `shop_party.s` in the runtime.

The party is drawn as objects right after the shop's windows' tiles, in
what coming back to the map restores; the RTP's System, the test game's,
takes all that room, so `release` shows no party —its `converter.log`
says so—. This runs on `plain-window`, drawn with `Dusk`, whose windows
take few tiles: it starts at the outfitter's, map 54, where Wren brings
Bartholomew, Ossie and the camp's purse, and the outfitter sells four
coats to the Hero, Wren, Bartholomew and Ossie:

    the Leather Vest  Wren wears it: "E" for her. Its `actor_set` names
                      thirteen actors, Wren alone of them, so the Hero
                      and Bartholomew cannot; Ossie, the fifteenth, is
                      past the list's end, and an actor the list does not
                      reach can equip the item —easyrpg's
                      `Game_Actor::IsItemUsable`, what the editor leaves
                      when actors are added after the item—: up for him
    the Quilted Coat  2 defense: up for the three with nothing on, and
                      down for Wren, whose vest is worth 3 (6 defense,
                      -3 agility)
    the Oilskin       3 defense: level for Wren
    the Mail Shirt    5 defense: up for all but Ossie, whom it leaves out

All in hardware frames: the shop stops the clock.

A Blurred Line's `test_shop_drawing.py`, in the ports, until 2026-11-30,
where the party, the gold and the cell before the armours seller of Lashe
City Interiors were written in RAM.
"""

from rm2k_snes_harness import Session

from play import close_the_boxes, step, walk_and_talk
from screens import compare, press, settled
from test_shop import opened, what

CARTRIDGE = "plain-window"
OUTFITTER = 54
HERO, WREN, BARTHOLOMEW, OSSIE = 1, 11, 12, 15
PARTY = (HERO, WREN, BARTHOLOMEW, OSSIE)
VEST, QUILTED, OILSKIN, MAIL = 285, 305, 306, 307
# What the outfitter sells, in its order.
WARES = [VEST, QUILTED, OILSKIN, MAIL]


def at_the_outfitter(core):
    """Wren and the others joined, and the shop open in front of the
    outfitter, two cells up from where the cartridge starts."""
    sess = Session(core, on=CARTRIDGE)
    sess.until("control at the outfitter's",
               lambda: sess.map_() == OUTFITTER and sess.has_control(), 600)
    walk_and_talk(sess, "left")
    close_the_boxes(sess)
    assert list(sess.party()) == list(PARTY), sess.party()
    step(sess, "right")
    return opened(sess, "up")


def ram(sess, name, n):
    """`n` bytes of the shop's party state: `TI_P_*` lives in bank $7E."""
    return list(sess.console.ram(sess.symbol(name) & 0xFFFF, n))


def drawn(sess, cap=30):
    """Frames until every member is in the colour and on the frame the ware
    asks for: the text takes the vblank first, so whoever changes arrives a
    frame or two after it —see the divergence `the-shops-party-window` in
    the book—, and what is there until then is what the ware before asked."""
    for _ in range(cap):
        usable = ram(sess, "TI_P_USABLE", 4)
        phase = sess.byte("TI_P_PHASE")
        walks = 1 if phase == 3 else phase
        if (ram(sess, "TI_P_PAL", 4) == [1 - u for u in usable]
                and ram(sess, "TI_P_UP", 4) == [walks if u else 1
                                                for u in usable]):
            return
        sess.console.run(1)
    raise AssertionError("the party was not drawn in %d frames" % cap)


def test_the_party_window_greys_out_and_points_its_arrows(core):
    sess = at_the_outfitter(core)
    s = sess.symbol
    up, down, level, worn = (s("TI_ARROW_UP"), s("TI_ARROW_DOWN"),
                             s("TI_ARROW_SAME"), s("TI_ARROW_EQUIPPED"))
    expected = {
        VEST: ([0, 1, 0, 1], {1: worn, 3: up}),
        QUILTED: ([1, 1, 1, 1], {0: up, 1: down, 2: up, 3: up}),
        OILSKIN: ([1, 1, 1, 1], {0: up, 1: level, 2: up, 3: up}),
        MAIL: ([1, 1, 1, 0], {0: up, 1: up, 2: up}),
    }
    assert ram(sess, "TI_P_N", 1) == [len(PARTY)]
    press(sess, "a", 8)                 # Buy
    for chosen, ware in enumerate(WARES):
        if chosen:
            press(sess, "down", 8)
        settled(sess)
        drawn(sess)
        compare(sess, "shop-party-%d" % ware, core, what(s("TI_BUY"), chosen))
        usable, kinds = ram(sess, "TI_P_USABLE", 4), ram(sess, "TI_P_KIND", 4)
        want_usable, want_kinds = expected[ware]
        assert usable == want_usable, (ware, usable)
        assert {k: kinds[k] for k in want_kinds} == want_kinds, (ware, kinds)
    # The walk, on the Mail Shirt: a member who can wear it changes frame,
    # and one who cannot stands still, through a whole cycle of the clock.
    seen = set()
    for _ in range(4 * s("TI_PARTY_RATE")):
        sess.console.run(1)
        seen.add(tuple(ram(sess, "TI_P_UP", 4)))
    assert {f[0] for f in seen} == {0, 1, 2}, seen     # the Hero walks
    assert {f[3] for f in seen} == {1}, seen           # Ossie cannot: still
