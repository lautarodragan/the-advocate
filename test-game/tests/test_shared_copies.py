"""A common event's copy that is the same in many maps, carried once.

The Postcard, common event 21, shows small pictures, so every map that can
turn its switch on gets a copy of it compiled with the map's own pictures
—`common_pages.rs` in rm2k-snes-convert—. The card rack and the four maps like
it, 380 to 384, get the same bytes, so the cartridge carries them as one
more shared body and each map's page only calls it: see `shared_copies.rs`
there. What is drawn is what the copy in the map drew.

Seen red with `SharedCopies::page` giving the body before its own.
"""

from rm2k_snes_harness import golden

from arrival import arrived

CARD_RACK = 380
POSTCARD = 1349
# What the card rack's Caller names on its third page, and where it got to.
STORED, GOT_TO = 3262, 3263
# The bank of WRAM a map's own bytecode lives in.
MAP_CODE_BANK = 0x7F


def test_the_copy_five_maps_share(core):
    """`postcard-rack`: the map's event turns the Postcard's switch on.
    It runs from the cartridge, one call deep, and shows its two pictures
    from the map's bank —the cartridge's set, which the shared body without
    a map would put up, stays down—; and it ends, and gives control back."""
    sess = arrived(core, "postcard-rack", CARD_RACK)
    sess.until("the postcard", lambda: sess.switch(POSTCARD), 60)
    for _ in range(10):
        sess.advance()
    assert sess.byte("call_depth") == 1, "the copy is not called"
    bank = sess.console.ram(sess.symbol("code_ptr") + 2, 1)[0]
    assert bank != MAP_CODE_BANK, "the copy runs from the map's WRAM"
    none = sess.symbol("PIC_NONE")
    assert sess.console.ram(sess._ram("PICC_SET"), 1)[0] == none, (
        "the pictures are the cartridge's set, not the map's")
    golden("postcard-rack", sess.image(), core)
    sess.until("the postcard over", lambda: not sess.switch(POSTCARD), 200)
    sess.until("control back", sess.has_control, 60)
    assert sess.byte("call_depth") == 0, "the call did not return"


def test_a_call_to_an_event_the_map_does_not_have_is_not_the_copy(core):
    """`postcard-not-called`: the map's only event is number 1, and its page
    calls event 2, by its number and by a variable, and asks which event
    stands at (0, 0), its own cell. RM2k skips the calls and stores 1; until
    2026-12-21 the copy was event 2, and each call showed the Postcard, and
    it stood at (0, 0) too, last, so the answer was the copy's."""
    sess = arrived(core, "postcard-not-called", CARD_RACK)
    shown = 0
    for _ in range(40):
        shown = max(shown, sess.byte("call_depth"))
        if sess.variable(GOT_TO) == 3:
            break
        sess.advance()
    assert sess.variable(GOT_TO) == 3, "the page did not get past its calls"
    assert shown == 0, "a call to nobody ran something"
    assert sess.variable(STORED) == 1, "the copy stands on the map"
    sess.until("control back", sess.has_control, 60)
    assert not sess.switch(POSTCARD)
