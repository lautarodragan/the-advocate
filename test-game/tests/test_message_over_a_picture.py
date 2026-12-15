"""A message without its window over a picture: the case
`message-over-a-picture`, on the meadow.

It is how a game draws a box of its own: the picture is the box, and a
transparent message (`MessageOptions` with its first field at 1) writes
over it. In RPG_RT the message window is above every picture, so the
letters are on the box. The console draws the pictures as objects of
priority 3, in front of both layers and of the message, which is BG2: an
opaque window masks the objects on its lines, but a transparent one must
not, since what is under it shows. So the box covered the letters —taro
saw it in Zounds' notebook, the description of a note, in
`tasks/zounds-the-notebook-window-flickers-clashes-with-messages-and-leaves-its-cursor.md`
in the tasks repository—. Now, while such a message is up, the pictures'
objects on its lines go under its letters: `pic_under` in the runtime's
picture_far.s.

The case shows `Panel`, 64x48, as picture 1 at the bottom of the screen,
waits, and types three lines of M over it, a box, with the message at the bottom
and transparent; then it puts the options back and erases the picture.
What is looked at: the panel's inside on the screen before the box, and
with the box typed. The letters cross it, so some of its pixels change.

Seen red with the tools before the change: not one pixel of the panel
changed with the box up.

What nobody checks: a picture half over the window's lines and half off
them —its objects on the lines go under the letters, and so under the
map's layer above there too—, a message with its window over a picture
—its lines mask the objects, as before—, and a mode 1 map.
"""

from rm2k_snes_harness import MESSAGE_SHOWN

from play import playing

# `Panel`, RPG_RT's 64x48 centred on (160, 200) of its 320x240, on the
# console's 256x224; two pixels in from each edge, whatever the scaling
# rounds.
PANEL = (int(128 * 256 / 320) + 2, int(176 * 224 / 240) + 2,
         int(192 * 256 / 320) - 2, int(224 * 224 / 240) - 2)


def pictures_up(sess):
    return [k for k, image in enumerate(sess.console.ram(sess._ram("PIC_IMG"), 16))
            if image != 0xFF]


def panel(sess):
    x0, y0, x1, y1 = PANEL
    px = sess.image().convert("RGB").load()
    return [px[x, y] for y in range(y0, y1) for x in range(x0, x1)]


def test_the_letters_are_on_the_picture(core):
    sess = playing(core, "message-over-a-picture")
    sess.until("the panel up", lambda: pictures_up(sess), 300)
    for _ in range(3):
        sess.advance()
    alone = panel(sess)
    assert len(set(alone)) > 1, "the panel is not on the screen"
    sess.until("the box typed",
               lambda: sess.byte("msg_open")
               and sess.byte("msg_state") == MESSAGE_SHOWN
               and not sess.byte("msg_upload"), 600)
    # A few ticks more, so the window has finished opening: `shown` in
    # test_colours.py.
    for _ in range(30):
        sess.advance()
    under = panel(sess)
    changed = sum(a != b for a, b in zip(alone, under))
    assert changed, "the panel covers the message's letters"
    sess.press("a")
    sess.until_control()
    assert not pictures_up(sess), "the case left its picture up"
