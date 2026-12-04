"""A page that hands the lead to someone it adds, on a party it presumes:
the hero is drawn as the new leader.

The case `party-full` fills the party —Kael, Bartholomew, Ossie and Pim—,
and `party-handed-over`, after it, brings Alda in, who does not fit, takes
Kael out, brings Fen in and takes the other three out: Fen is left alone,
and RM2k draws the hero with Fen's graphic. Each is a page of its own, as
RM2k's pages of different maps are, and the second one presumes the party
the first one left: the actors it takes out before it brings them in.

It is Vampires Dawn's intro, which taro found playing on 2026-12-03: its
Introhaus' page brings Asgar in and takes the Boy out, with the party two
other maps' pages left, the Boy alone, and the converter, which plays each
page from the cartridge's party, from an empty one and in its map's file
order, never put Asgar first. He had no row in any map's actor table, and
the hero walked undrawn —see `possible_leaders` in the converter's
`scan.rs`, and `tasks/vampires-dawn-asgar-is-not-drawn.md` in the tasks
repository—. Here, played from an empty party Alda leads, and from the
Hero's she goes behind him: only from the party it presumes does the page
leave Fen leading. `party-full` comes after it on the shelf, so the file
order does not find it either.

Seen red with the tools before the change: the party ends as Fen alone
and the hero has no pose table to be drawn with.
"""

from rm2k_snes_harness import core_name

import sheet
from play import boot, run_case

KAEL, BARTHOLOMEW, OSSIE, PIM, FEN = 7, 12, 15, 16, 13
# Fen's cell of People1, facing down as the hero is on the tester.
FEN_LOOKS = ("People1", 6)
DOWN = 2


def test_fen_takes_over_a_full_party_and_is_drawn(core):
    sess = boot(core)
    run_case(sess, "party-full")
    sess.until_control()
    assert sess.party() == [KAEL, BARTHOLOMEW, OSSIE, PIM], sess.party()
    run_case(sess, "party-handed-over")
    sess.until_control()
    assert sess.party() == [FEN], (
        "the hand-over leaves Fen alone, and the party is %s" % sess.party())
    poses = sess.console.ram(sess.symbol("hero_poses") & 0x1FFFF, 3)
    assert poses[2], (
        "Fen leads and the meadow's actor table has no row for him: the "
        "hero has nothing to be drawn with")
    # Who is drawn is read from the VRAM, which bsnes's libretro core does
    # not expose.
    if core_name(core) == "snes9x":
        assert sheet.shows(sess, FEN_LOOKS, DOWN), "the hero is not drawn as Fen"
