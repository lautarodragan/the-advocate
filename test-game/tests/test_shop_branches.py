"""A shop's branches: `OpenShop` with `Transaction` and `NoTransaction`.

After the shop closes, the page goes on through the "bought" branch if
something was bought or sold, and through the other one if not: easyrpg's
`CommandOpenShop`, whose continuation sets the sub-index of the shop's
indentation by `Scene_Shop`'s `did_transaction`. The why of each byte is at
`SHOP_TRANSACTION` in the compiler of `rm2k-snes-events`, and the flag in
`if_traded`, in the runtime's `shop.s`.

The camp's tinker, left of the barrel, opens the pack twice in a row —Herb
Tea, a zither and an acorn—: the first shop's bought branch writes 1 in
variable 2503 and its other branch 2; the second's, the same in 2504; after
both, 2505 gets 1, so a page that did not reach its end says so. The barrel
gives the 500 G and what is sold.

A Blurred Line's `test_shop_branches.py`, in the ports, until 2026-11-30,
where a test page opened the shops.
"""

from play import TITLE_HEADROOM, step, tap, talk, with_the_stores

FIRST, SECOND, AFTER = 2503, 2504, 2505
BOUGHT, NOT_BOUGHT = 1, 2
HERB_TEA = 290
# `TI_SECOND`: how long the shop's "bought" and "sold" line stays.
LINE = 60


def count(sess, number):
    return sess.console.ram((sess.symbol("far_items") & 0x1FFFF) + number, 1)[0]


def press(sess, button, frames=8):
    tap(sess, button)
    sess.console.run(frames)


def at_the_tinker(core):
    """The barrel opened, a step left, and A on the tinker below."""
    sess = with_the_stores(core)
    step(sess, "left")
    talk(sess, "down")
    return wait_for_the_shop(sess)


def wait_for_the_shop(sess):
    """In frames and not in ticks: the shop freezes the clock."""
    for _ in range(3000):
        if sess.byte("menu_open"):
            sess.console.run(TITLE_HEADROOM)
            return sess
        sess.console.run(1)
    raise AssertionError(
        "the shop did not open: the page with its branches did not compile")


def leave(sess):
    """From the main mode, with the cursor on Buy: Leave, the third
    command."""
    press(sess, "down")
    press(sess, "down")
    press(sess, "a", 20)
    assert not sess.byte("menu_open"), "Leave did not close the shop"


def buy_a_tea(sess):
    before = count(sess, HERB_TEA)
    press(sess, "a")                    # Buy
    press(sess, "a")                    # the Herb Tea
    press(sess, "a")                    # how many: one
    assert count(sess, HERB_TEA) == before + 1, "the Herb Tea was not bought"
    sess.console.run(LINE)
    press(sess, "b")                    # back to the main mode, on Buy


def sell_a_tea(sess):
    before = count(sess, HERB_TEA)
    press(sess, "down")
    press(sess, "a")                    # Sell
    # The Way Home, which the hero carries from the start and which has no
    # price, first; the Herb Tea below it.
    press(sess, "down")
    press(sess, "a")                    # the Herb Tea; how many: one
    press(sess, "a")                    # sold
    assert count(sess, HERB_TEA) == before - 1, "the Herb Tea was not sold"
    sess.console.run(LINE)
    press(sess, "b")


def the_end(sess):
    for _ in range(300):
        if not sess.running_a_page():
            break
        sess.run(1)
    assert sess.variable(AFTER) == 1, "the page did not go on past EndShop"
    return sess.variable(FIRST), sess.variable(SECOND)


def test_leaving_without_a_deal_goes_through_the_did_not_buy_branch(core):
    sess = at_the_tinker(core)
    leave(sess)
    wait_for_the_shop(sess)
    leave(sess)
    assert the_end(sess) == (NOT_BOUGHT, NOT_BOUGHT)


def test_buying_goes_through_the_bought_branch_and_only_in_that_shop(core):
    """And the next shop starts with no deal, as each `Scene_Shop` starts
    with `did_transaction` false."""
    sess = at_the_tinker(core)
    buy_a_tea(sess)
    leave(sess)
    wait_for_the_shop(sess)
    leave(sess)
    assert the_end(sess) == (BOUGHT, NOT_BOUGHT)


def test_selling_is_a_deal_too(core):
    sess = at_the_tinker(core)
    leave(sess)
    wait_for_the_shop(sess)
    sell_a_tea(sess)
    leave(sess)
    assert the_end(sess) == (NOT_BOUGHT, BOUGHT)
