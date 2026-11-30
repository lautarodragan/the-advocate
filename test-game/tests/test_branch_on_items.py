"""`ConditionalBranch` on an item carried, an item worn and a skill known.

The case `branches`, from the tester's "Commands", asks six times, each
branch setting a variable when it holds: whether the party carries the
Key, item 21, before and after a `ChangeItems` gives it; and of Wren,
actor 13, who is in no party —RM2k asks the actor all the same—, whether
he wears the Sword, which he starts with, or the Key, and whether he
knows Spark, skill 2, which he learns at level 1, or Ember, skill 3. Each
pair is one that holds and one that does not, so a branch that always
answers the same is red either way.

It came from A Blurred Line's suite, in the ports, on 2026-11-29, where it
was the goldens `branch-item`, `branch-equipment` and `branch-skill`, each
with its `-no`, with Kersh and items 82, 84 and 90; seen red there with
each path's `beq` changed to a `bra`, both ways.
"""

from play import playing


def test_the_branches_on_an_item_an_equipment_and_a_skill(core):
    sess = playing(core, "branches")
    sess.until("the case over", lambda: sess.switch(1401), 300)
    held = {v: sess.variable(v) for v in range(2240, 2246)}
    assert held == {2240: 1, 2241: 0, 2242: 1, 2243: 0, 2244: 1, 2245: 0}, (
        "the Key carried, not carried; the Sword worn, the Key not; Spark "
        "known, Ember not: the branches gave %s" % held)
