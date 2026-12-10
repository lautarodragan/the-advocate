"""An actor only a common event puts in the party: drawn when leading, and
named in the battle's band.

The case `joins-by-a-common-event` calls common event 79, the Muster,
which calls 80, the Recruit: Rook joins and the Hero leaves, so Rook
leads. No page of any map and no other case adds Rook. The converter decides
who can be in the party —for the names and faces the cartridge carries—
and who can lead —for the actor table every map loads— from the
`ChangePartyMembers` it finds, and until 2026-12-10 it looked only at the
maps' pages: Rook had no row in the meadow's actor table, so the hero
walked undrawn, and no name, so the battle's band had his HP and nothing
to its left. Now the members count every common event's, and the leaders
follow each page's calls into the common events, and the ones those call
—see `party_changes` and `walk_party` in the converter's `scan.rs`—.

Chajá found it on 2026-11-29 with the arena's team brought in so; see
`tasks/an-actor-who-joins-only-through-a-common-event-is-left-out.md` in
the tasks repository. `joins-by-a-common-event-battle` does the same and
fights the Avispón: the band, with Rook's name, is a golden in each core.

Rook is drawn with People1's sixth cell, Kael's and Fen's, so leading
costs no map a palette: the test is whether the table has his row, not
his colours.

Seen red with the tools before the change: the meadow's actor table has
no row for Rook, and the band has no name.
"""

from rm2k_snes_harness import core_name, golden

import sheet
from play import playing

ROOK = 17
ROOK_LOOKS = ("People1", 6)
DOWN = 2


def test_rook_leads_and_is_drawn(core):
    sess = playing(core, "joins-by-a-common-event")
    sess.until_control()
    assert sess.party() == [ROOK], sess.party()
    poses = sess.console.ram(sess.symbol("hero_poses") & 0x1FFFF, 3)
    assert poses[2], (
        "Rook leads and the meadow's actor table has no row for him: the "
        "hero has nothing to be drawn with")
    # Who is drawn is read from the VRAM, which bsnes's libretro core does
    # not expose.
    if core_name(core) == "snes9x":
        assert sheet.shows(sess, ROOK_LOOKS, DOWN), "the hero is not drawn as Rook"


def test_rook_is_named_in_the_band(core):
    sess = playing(core, "joins-by-a-common-event-battle")
    for _ in range(1200):
        if sess.byte("menu_open") and sess.byte("BA_MODE") == sess.symbol("BA_M_COMMAND"):
            break
        sess.console.run(1)
    else:
        raise AssertionError("the battle did not reach its commands")
    sess.console.run(30)
    golden("joins-by-a-common-event-band", sess.image(), core)
