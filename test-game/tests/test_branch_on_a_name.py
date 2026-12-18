"""`ConditionalBranch` on an actor's name: `GetName() == com.string`, letter
by letter, with the name the actor has now.

The case `branch-on-a-name` asks thirteen times, and each answer leaves 1 in
a variable from its branch or 2 from its `else`. It asks for Hero with the
database's name, renamed "Hiro", and given "Hero" back by a second
`ChangeHeroName`, which is another rename and the same string; for Una, the
other one it renames, so that each one's name is seen to be their own; and
for Fen, whom nobody renames and whose answer is known when building. Each
question that holds has one beside it that does not, one of them the same
letters in another case, which RM2k tells apart.

The branch is for Ib, whose word panels ask for the name the player typed;
until 2026-12-18 it stopped its page. Seen red with each of `actor_name`'s
two `beq` to the yes turned into a `bra`, and without the second one.
"""

from play import playing

YES, NO = 1, 2


def test_the_branch_on_an_actors_name(core):
    sess = playing(core, "branch-on-a-name")
    sess.until("the case over", lambda: sess.switch(2360), 300)
    asked = [
        ("Hero", "the database's name", YES),
        ("Hero", "'Hiro' before it is his", NO),
        ("Hero", "'Hero' once he is Hiro", NO),
        ("Hero", "'Hiro' once he is Hiro", YES),
        ("Hero", "'hiro' once he is Hiro", NO),
        ("Una", "the database's name", YES),
        ("Una", "'Uma' once she is Uma", YES),
        ("Una", "'Una' once she is Uma", NO),
        ("Hero", "'Uma', which is Una's", NO),
        ("Hero", "'Hero' given back", YES),
        ("Hero", "'Hiro' once he is Hero again", NO),
        ("Fen", "the database's name", YES),
        ("Fen", "'FEN'", NO),
    ]
    wrong = [f"{who} asked for {what} answered {got}, not {expected}"
             for (who, what, expected), got
             in zip(asked, (sess.variable(2600 + k) for k in range(len(asked))))
             if got != expected]
    assert not wrong, wrong
