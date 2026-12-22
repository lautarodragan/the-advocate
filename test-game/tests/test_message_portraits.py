"""The portraits a game draws beside its messages with pictures: a picture
where the map has room for it, and the message's face where it has not.
`message_frames/portraits.rs` in the converter, and `message_face.s`.

One prompter on two maps, from the guide, as Ib does it: common event 570
sets a blank face, which keeps the text away from the left, a transparent
window and its frame; the page shows `SpeakerAda`, a 72x71 picture, where
the face would be, and says a line; then `SpeakerBo` under the same number,
and another; and 571 takes it all away before the last line.

* **The footlights, map 761**, have nobody but the hero: the portraits are
  the pictures they are in RM2k, at their size.
* **The full house, map 762**, has a crowd that takes the sprite palettes:
  there each is the face of its message, 48x48, inside the same frame, and
  it goes when the picture would.

With the tools before this the full house's two lines have no portrait.
"""

from rm2k_snes_harness import MESSAGE_SHOWN, golden

from play import boot, go_to, walk_and_talk

FRAMED = 0x80


def shown(sess):
    sess.until("a box up", lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    sess.run(30)


def three_boxes(core, label, name, faced):
    sess = boot(core)
    go_to(sess, label)
    sess.until("control", sess.has_control, 600)
    walk_and_talk(sess, "up")
    for box in ("ada", "bo"):
        shown(sess)
        assert sess.byte("MSG_PLACE") == FRAMED | 2
        assert sess.byte("MSG_FACE_DRAW") == (1 if faced else 0)
        golden("%s-%s" % (name, box), sess.image(), core)
        sess.press("a")
    shown(sess)
    assert sess.byte("MSG_FACE_DRAW") == 0, "the portrait stayed"
    golden("%s-nobody" % name, sess.image(), core)
    sess.press("a")
    sess.until("the prompter over", sess.has_control, 300)


def test_a_portrait_that_fits_is_its_picture(core):
    three_boxes(core, "Footlights", "portrait-picture", faced=False)


def test_a_portrait_that_does_not_fit_is_the_message_s_face(core):
    three_boxes(core, "Full house", "portrait-face", faced=True)
