"""`ConditionalBranch` on an item carried, an item worn, a skill known and an
actor in the party.

The case `branches`, from the tester's "Commands", asks eight times, each
branch setting a variable when it holds: whether the party carries the
Key, item 21, before and after a `ChangeItems` gives it; and of Wren,
actor 13, who is in no party —RM2k asks the actor all the same—, whether
he wears the Sword, which he starts with, or the Key, and whether he
knows Spark, skill 2, which he learns at level 1, or Ember, skill 3; and
whether the Hero, who starts in it, and Wren are in the party. Each
pair is one that holds and one that does not, so a branch that always
answers the same is red either way.

It came from A Blurred Line's suite, in the ports, on 2026-11-29, where it
was the goldens `branch-item`, `branch-equipment` and `branch-skill`, each
with its `-no`, with Kersh and items 82, 84 and 90, and `test_party_branch.py`'s
`branch-party` and `branch-party-no`; seen red there with each path's
`beq` changed to a `bra`, both ways, and the party's with the `if_actor`
of before 2026-09-21, which always said yes.
"""

from play import playing


def test_the_branches_on_an_item_an_equipment_and_a_skill(core):
    sess = playing(core, "branches")
    sess.until("the case over", lambda: sess.switch(1401), 300)
    held = {v: sess.variable(v) for v in range(2240, 2246)}
    assert held == {2240: 1, 2241: 0, 2242: 1, 2243: 0, 2244: 1, 2245: 0}, (
        "the Key carried, not carried; the Sword worn, the Key not; Spark "
        "known, Ember not: the branches gave %s" % held)


def test_the_branch_on_an_actor_in_the_party(core):
    sess = playing(core, "branches")
    sess.until("the case over", lambda: sess.switch(1401), 300)
    held = [sess.variable(v) for v in (2246, 2247)]
    assert held == [1, 0], (
        "the Hero is in the party and Wren is not, and the branches gave %s"
        % held)
