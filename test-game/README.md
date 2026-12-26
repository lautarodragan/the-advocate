# The test game

A game of our own, written as text and with free assets, for the engine's
ROM tests to live in. Until it exists they live in A Blurred Line, whose
suite tests what RPG Maker 2000 does using that game as a stage; this is
where they come back to, one by one. Why, and the plan, are in the book:
the research "The test game" and the page on the test game under "Project
progress".

Today it is a skeleton: the meadow —the Exterior ChipSet, the hero, an
elder with People1's CharSet, and a signpost and a board that lead to
everything else, see "Playing it"—, a test that boots the cartridge, walks up
to the elder and reads what he says, the first engine test brought back
from A Blurred Line —switches past 1023— and the first born here: a chain
of nested calls that returns. And two more maps with the same ChipSet,
the garden and the showcase, where the console loses colours: a little,
and too much. They are the book's examples of the lossy optimizations,
next to RM2k's drawing of the same. And a fourth, the clearing, with no
events at all, and two big ones: the plain, 200x200, and the vast, too big
for the console's WRAM, whose grid stays in the cartridge. And the ring, which loops on both
axes, with two walkers that go round it. And the terrace, a slab of grass
in a night sky that scrolls on its own, where three walkers go round
under a transparent box in the middle of the screen, and then in the
rain, which an event starts when talked to. And the grove, a pond under
a canopy of crowns, where six boxes without their window go over the
crowns and the water under a sepia tint: the heaviest vblank a message
window has given us. And the lookout, whose
night sky a parallel page swaps for a dawn, and whose dispatcher sends the
hero on when its switch is on. And the doors, two rooms of one map crossed
by teleports to itself, with a door that opens, a hatch to stand on and
an awning that, opened, goes above the hero;
and the patchwork, 60x60 of stripes no two neighbouring rows draw alike,
for the camera. And the erasure, a bare field where a statue and a
pacer erase themselves, and a loop leads back to the same map. And the
anvil, where a battle animation falls on a crate and a slab drawn with a
ChipSet tile, and flashes them. And the frost, a field with a hedge down
the middle whose events swap its ChipSet for a winter's and for one that
lets the hero through the hedge, and back. And the forest, 30x22: 2x2
trees whose crowns the hero walks behind and whose trunks block, a pond with deep water in the middle and a dirt path, on
its own ChipSet entry, the Exterior with those trunks and the water not
walkable. And the bridge, on the forest's ChipSet, 72x20 and written by a
script: two ponds with a bridge of planks across, whose rotten ones drop
the hero into the water and onto the shore, and a road home on its east
edge, 146 events where the console's RAM holds 120. And the mill, the
anvil's bare field with a switch panel drawn into the background, whose
two pages start and stop the millstone, a parallel common event that
counts its turns, and a miller who says how many. And the bandstand, with a theme of its own —Vivaldi, the
Mutopia Project's—, a fiddler and a singer who play another, and three
rooms, a lawn, a shed and a hall, each a way a map's music goes, with a
flautist in the shed whose theme belongs to no map. And the yard, 100x100 of grass with a lattice of flowers, where
the routes walk: a walker, a ghost with no graphic, a keeper in a pen of
bushes for the diagonals, a row of bushes and a short hedge, a mat that
says so when stepped on, a chest and some petals, a talker, a cart drawn
facing one way, and a hopper on a bush. And the gallery, the same grass
with no character but the hero, so that its sprite palettes are for the
pictures its director shows. And the promenade, 40x40 of the same grass,
where the hero stands and walks: a pond of the ChipSet's animated water, a
row of its three animated tiles, a crown of the layer above, four walkers
just past the bottom of the screen and a sign on the layer above. And the window, the starry panorama over a
strip of grass, with a tree drawn by four events with the ChipSet's tiles, and a
runner whose laps teleport the hero back to where they started. And the workshop, 40x30 of the meadow's grass, where the
tester's event and command cases happen: a Mover and his Twin, a Still who says two
boxes, a chest that shows by a variable and opens with the Key, the Called
and the Uncalled, who show each on a switch, and a
Director with no graphic whose autostart pages, chosen by variable 2210, are
what a case asks the map to do once it is there, and a Reckoner with none
either, number 20 after a gap, whose two pages are called by variables, and
a Forker, whose page jumps away in one arm of a branch and not in the other,
and the Rounds, whose branches come one after another and the first jumps; and under it in the map
tree the vault, the gallery's grass, which forbids saving and escaping
where the workshop allows them, with a Sentry and a Spy whose parallel
pages switches turn into others, and a Lever that turns them. The showcase's ChipSet gives its first four tiles a
terrain each. And the parley, the clearing's field, where what asks is a
parallel: a Surveyor's page and four common events that the tester's cases
turn on, over a Walker the foreground runs. The islet, seven rows of
grass in the middle of the ChipSet's empty tile, where RM2k shows its clear
colour, and the reverie, the same under a veil that slides in and stays. And the
interlude, the bandstand's ground again, whose conductor asks for a song
while another one fades. And the mural, 28x20 of the ChipSet's empty tile
over a panorama of its size, so the painting is the map, whose painter swaps
it for the same one with its door open and for the night's; and the
copybook, the same painting behind a strip of grass, whose awning, a picture
drawn into it, comes off one copy. And the belvedere, the
lookout's grass under its night sky, with nobody on it: the pages that jump
to it say it is dawn. And the crossing, four cells
with two events standing on each, where every one whose trigger matches
fires. And the satchel, which a parallel common event shows over the
meadow as one big picture with a piece for each thing in it. And the
counters, the clearing's field with bars of one, two, three
and four counter tiles and a keeper behind each, whom the action key
reaches across up to three, and a plank above the hero that is a counter
beside one that is not, which a director swaps. And the greenhouse, the
gallery's grass again, where a caption grows out of a point and a gondola
is shown at 300 % over a screen tinted black. And the drift, the same grass,
where two digits that go with the map are moved while the camera pans; and the
casement, the mural on one screen under the lantern's night, where somebody
walks behind a piece of the mural shown over it with a hole. And the scree, a
pad of grass among one cell of each of many tiles under a sky of one colour,
which its event tints; and the canteen, the
clearing's field, where the arena's team starts a battle hurt and with three
medicines for the whole party; and the sundial, the same field, where digits
fade and slide for as long as eight seconds; and the shuttle, the same field
again, where they are sent back to where they were shown; and the mosaic,
where two dozen tiles turn into planks and then into stones. And the
kaleidoscope, 66x66 with no two cells alike, which no console map holds and
the converter leaves out, saying so. And the album, which carries more than
255 big pictures. And the easel, the mural behind a strip of grass,
where a sitter speaks in the puppet theatre's frame and a critic with
nothing around his words. And a common event that shows a box with
escapes the console
cannot show, which it drops and the build lists, one that changes the
map's ChipSet, which it drops too, and one with letters outside ASCII,
which it draws or shows plain. And a case that puts six small pictures
up on the meadow at once and slides two of them, one that fades a
curtain over the whole screen out without waiting for it, one that puts
a drape over the curtain and takes it down to show the curtain again, one
that puts two digits around the curtain, one under it and one over it, one
that puts a digit over a chart of parchment of more than 512 tiles, one
that shows the chart after a sheet of parchment too big to leave the
sprites alone, one where a number is the curtain's, then a digit's, and then
that of a picture the console leaves out, one that fights and opens the slot
screen under the chart and then jumps to the throng and shows the parchment
and the chart there, one that opens a box over a big picture on the lookout
and on the haze, one that types boxes in the System's colours and at
three speeds, and two that put a big picture that does not cover the screen over the lookout's
panorama and over the haze, and six that darken what is there with a black
picture over the whole screen: the workshop, with a message, with a flash and
in a fade, the digits and the curtain, and the veils of the reverie and the
haze. The database has three
actors —the Hero, Alda and Bram, who is in no party— and one item, the
Sword, for the cases that read an actor's stats; and Zoë Peña, the Poción
Ácida and the Avispón, an actor, an item and the one enemy of the first
troop, whose names carry letters outside ASCII for the text screens.
And Ivo and Una, a Poison, the Phoenix and the Thorn, whose one skill
stings the whole party, for the case where a poisoned actor falls in
battle and is raised. And Blind, a condition that ends with the battle, for
the party's conditions across one. And the Antidote, the Remedy and Cure,
which cure them. And Fen, who wears the Sword and knows Spark and
not Ember, and the Key, for the branches on what is carried, worn and
known.
And the arena, where battles are fought: its team —Kael, Mira and
Tobb— is the party on arriving, a drummer changes how often beasts come,
and below its fence the field, an area of the tree whose Wasps come every
eight steps or so; and the strip, a field where they come on every step.
The arena's fighters, each a battle when talked to: the Sentry, the
Runner, the Brawler and his Champion, the Swarm, the Quartermaster and the
Squire, who brings Pell; the Nurse, the Medic, the Alchemist, the
Herbalist and the Mechanic, who hand out items; the Scholar, who teaches
Kael every skill; the Reaper and the Mourner, who fell the team before
their battle, and the Hexer, who fells it and sends it to the field; the
Smith, who arms the team with weapons of an attribute against the Golem;
the Warden, who leaves Kael alone with Heat Barrier against the Drake's
Flame Field; the Tinker, with special items; the Mason, whose Bulwark no
attack gets through; the Herald, who teaches a switch skill for the map
and one for battle, and Mira one that costs 100 SP; the Armorer, with a weapon past the 255th item; and
the Lamplighter, whose Wisp has 1 HP; the Bard, who plays a song before
his battle, the Piper, who gives the battle another, and the Drainer, who
leaves Kael short with no battle at all; the Oracle, whose Aura troop
has pages by switch and by variable; the Beekeeper, whose Queen calls her
hidden guards by her HP; the Skipper, whose Skiff casts off on turn 1; and
the Sculptor, whose Statues taunt every three turns. And the annex, the
arena's second row, whose fighters' Trial has the pages that change the
party: a summon, undone by a common event after the battle, Life for
Strength, the Sacrifice and a radio; and the Carver, the Captain and the
Tamer, whose pages flash, tint, end the battle and put conditions on the
enemies; the Assessor, the Mentor, the Looter and the Hoarder, whose
victories level up, teach and drop; and the Undertaker, the Sage, the
Healer and the Elder, who move the team's experience with RM2k's own
commands; the Pyro, whose Huddle is three Wasps that cover each
other; and the Conjurer, who arms Kael with the Steel Gauntlet and
Firestorm against the Coven, whose Imp spends its SP on Hex. And the
Council, eight enemies of seven drawings whom the tester's `troop-faces`
fights, whose pages talk with their faces on. And the Inn,
paved with the one tile of a terrain whose backdrop no battle asks for,
where a pest's Wasp is fought before the innkeeper's greeting, by a
cupboard drawn into the background, and a moneylender lends 15, 5 or 4
gold and roughs the party up. And the quarry, whose rubble counts two and
a half times the grass for random encounters, with a Moth to fight. The
battle plays the database's
song, Vivaldi's RV 540, and the RTP's sound effects the database names. And Ada, Bo, Cy, Dee, Eli, Fay,
Gil, Hal, Ivy and Jo, ten actors with a face of `Actor1`'s each, whom the
tester's `faces-everyone` and `faces-saved` add to the party: with Wren and
Bartholomew, twelve faces, more than the pause menu's bank held when it
kept one per actor; and `actor-face-changed`, whose `ChangeActorFace` gives Ada
a face of `Actor1`'s no actor has in the database, and saves.
Each test names the column its fighter stands in.
And the thicket, whose terrain hides a character's feet in a bush, on a
map whose folk take sprite palettes past the third; and on its ChipSet
the marsh, a band of swamp that hurts whoever steps on it except whoever
wears the cobbler's Wading Boots, and a gate that asks for a password
whose answer leads to the quarry. And the observatory, a
slab of grass with a save point and ten stargazers in a row in a sky that
scrolls on its own; and the outfitter's, where Wren brings Bartholomew and
Ossie to try on four coats, a weathercock brings dusk, rain and a timer,
and two gates lead to the reading room and to the observatory. And the
kiosk, a bare room that plays nothing, where a jukebox plays the
musicians' theme and then three sound effects on the same frame, and a
speaker plays one alone: with MSU-1, the theme from its track and the
effects from the `.msu`. And the belfry, the same bare room, where a bell
rings again before its last ring has died out and a messenger sends the
errand, a parallel common event that turns its own switch off between two
messages, and a rope that calls the Sexton, an automatic common event; and the street, 40x30, with fourteen doors that each look at
the hero every frame from a parallel page, where a drizzle —another
parallel common event— chimes when the guide turns its switch on on the
way there.
And the cloister and the chapel, two walled rooms of grass with the
mill's switch panel drawn into each one's background and a door to the
other: in the cloister the hero walks every way until a wall, past an
event whose autostart page is empty, and Alda and Ivo take the lead from
Nobody, actor 14, who has no picture; in the chapel Nobody's friend gives
it to him, and a hopper walks through walls and jumps onto one. And the
wings, an open field, whose stage manager, cued, tints the screen and
sends the hero to the cloister; two marchers step in place there with
nothing on their pages, and a keeper's touch page is triggered from the
cell in front. And the parade and the drill, two more open fields, whose
people step in place or stop as a page of theirs says: a Clock halts them, a
Bell starts one who stood still, and an Order sends them a route, on the
drill to fourteen at a time. And the racetrack, another, whose Order and
Recall send four runners over it and back, at the speed each one's page has,
which a Whistle changes. And the costumes, where a Fitter's routes dress,
undress and turn four people, a Call sends eighteen ushers' routes for their
route slots, a Bell changes everyone's page and a Pest is a battle to come
back from. And the detour, another field, whose Order sends four people over
it and changes their pages on the way, and whose Spur speeds up who walks
by its page. And the hourglass, whose parallel pages a Cloud and a Curtain take
away and bring back. And the milestone, where an Order sends five people
whose new pages lend the route another frequency, facing lock or layer. And the turnstile, whose people
push against a Post until an Order turns them away; and the trapdoor, whose
parallel pages bring the next of their own; and the menagerie, whose animals
have more colours in their blocks of the CharSet than in what is seen of them;
and the tollgate, whose people are sent on a route before and after their next
page; and the slip, whose Ferry and Barge jump to the jetty and the quay and
move there who no page of theirs does, and whose Skiff and Raft dress and hide
the hero right before the jump; and the turnkey, whose Key unlocks the
facing of people whose page fixes it; and the barracks, whose Bugle
brings them pages that fix it and draw the same; and the reception, where a
parallel asks for a screen while another one's box is up; and the waiting room,
where one shows a box while the foreground's page waits; and the gatehouse,
whose four get a page that answers nobody while they talk to the hero; and the
dojo, a battle whose items heal nothing or turn a switch on; and the
courtyard and the grandstand, whose ushers a Call turns around, and whose
Photographer puts a picture over the screen and whose Challenger starts a
battle, for them to be seen turned as soon as the map comes back: in the second
the onlookers are more than the console has sprite slots for; and the wicket,
a gate of twelve events drawn with the ChipSet's tiles, a lintel over a fence,
that its keeper slides open for the hero to walk into: each is up to four 8x8
objects; and the pen, two fences of such events under a heavy rain, which are
more objects than the console has, and where a clock starts after a while. And
the orchard and the bazaar, whose signs show boxes in colours without a window
over crowns and over roofs, in a cartridge of their own. And the emporium, one
of each of the Exterior's tiles, more than VRAM holds at 8 bits, so its ground
goes at 4, whose Merchant tints it, paves it, covers it and makes it rain, a
sale at a time; and the arcade, the same on a map that loops. And the storeroom,
a row of trees whose one gap is filled by a crate, an event drawn with a tile
that blocks, until a porter pushes it out; and the rookery, where more flyers
than the console walks at once go about above a row of trees, and a ringer
sends down a bell from among them; and the causeway, where a Foreman sends
twelve pavers one step on and then moves some of them again, and a Ledger
counts as far as it is told on every tick; and the cellar and the burrow under
it, whose Lamplighter leaves in the dark all but a light round the hero.
And `nobody`, a
cartridge of the clearing alone that starts led by Nobody: a map where nobody is
drawn.
And the vigil, the mill's bare field, where a bell brings six mourners and
takes them away —one switch, each drawn past its cell, so they go into
the background as a group— and a pest beside them starts a battle, to
come back to them.
And the reading room, whose notice board, low sign, clerk and grove sign
put the message window in every place, with and without its background,
with its arrow, a choice's bar, a face beside it and the layer above under
it; the dressing room, whose wardrobe changes the System for dusk's and
saves with it; the library, whose long book runs the cartridge's text
past a bank; and the parlour, where a staff door, a barber and a dreamer
ask with a choice, a chatter talks as often as asked, a doorman only to
whoever is let in, four twins turn to face the hero or do not, and a
caller and a porter play a tape while a clock sends the hero to the back
room, and a scoreboard counts down with two digit pictures; in the back
room, a lever swaps the floor's planks and the crowns above the hero. And
the square, where two whom a route walks turn to whoever talks to them, and
the fair, a crowd too big for the sprite bank, which gets a cache of
slots.
And a title, a dusk too busy for the console's 8-bit title, so its 4bpp
path is the game's own; and the camp, where a save point keeps the game
and Wren and Bartholomew, actors with faces, join the party —Wren wearing
her vest and handing over her spare gear, and their experience five and
four digits wide—; a barrel of stores, a larder, a heap of trinkets, a
pedlar and a junk dealer whose items go past the cartridge's 255th, and an
armourer with the shops' second set of words; Ossie, who joins worn
out, and Pim, who takes the Hero's place, for a party of four with skills
to use from the menu; a medicine chest, and a stillroom shelf whose
draughts heal the same every time; a wasp nest to fight at; a night
watch who takes saving, the menu or running away off-limits; a fire-eater
whose tricks singe the party, knock Bartholomew out or poison everyone;
and a tinker whose two shops in a row tell the page whether something was
bought.
And the tramway, under a strip of the night sky, where a conductor's ride
shakes the screen, turns the hero and changes how the sky scrolls, a
ghost stands translucent and two couriers walk east until a dispatcher
sends them back; the shaft, a map that is nothing but its panorama,
falling past; and the depot, where a cable car hangs over the edge of a
field on a ChipSet baked out of a picture —`ChipSet/Depot.png`— and
its panorama goes in
mode 1. And the ridge, the lookout's slab in the night sky under a page
that slides over it, which would be a veil anywhere else and which the
converter leaves out; and the canopy, the same page over grass that
covers its night sky everywhere, where it is the veil. And the haze, the
same slab under a mist that slides over a sky scrolling on its own on
both axes, which goes in mode 1, the mist in BG3, and a watcher on the
slab who says so; and the mist, the haze's slab and sky again under its
mist at 250 %, slid more than half a screen every sixteen seconds, as The
Way's intro. And the fogwood, the canopy's page over grass and six
trees the hero walks under, which the project puts over mode 1: the trees
in BG2, over the hero to the pixel, and the mist in BG3. And the flight,
the fair's grass with ten wanderers far east and three that flee from the
hero by the west end: more walkers by a movement type than the console
walks at once. And the overture, the vestibule and the
foyer, for what a map's events do once in the black before it shows: a
song over the map's, a tint, a picture and a tile; a teleport at once, so
the vestibule is never seen; and an erased screen and a save screen that
wait for the foyer to show. And the compline, where two autostart pages wait
for their turn on the same frame. And the throng, the same grass with a doorkeeper by the
top hedge and forty onlookers below him, every one a still pose of its
own: more characters on one screen than the map's sprite slots. And the
gate, map 110, past `below` and in `added`: the showcase's upper tiles
over the meadow's grass, ten guards and a banner faded in on arrival as a
band of BG2, which the "+above" layout reaches only first in the sprite
bank.
And the rehearsal, map 150, the kiosk's bare room with a song of its
own at tempo 130: a conductor asks for it at three others, a page-turner
starts it over or offers a night, a pest brings a battle, and there is a
save point.
And the encore, map 600, the same room with no song of its own: a conductor
plays a song, fades it out or stops it, a prompter remembers the one that is
on, and a pest, the prompter's night and a save point give it back. And the side stage, map 601,
the same room again: a soundman plays a song in the middle, on the left, on
the left and slower, or on the right.
And the listening room and the den, maps 840 and 841, the same room twice: a
soundman plays, in the middle or on the left, the song the project says starts
over for another balance, and an usher leads to the den, whose own song it is.
And the reprise, map 620, the same room with no song of its own: a conductor
gives the battle the song he plays, fades it out or ends the game to it, and
a pest brings the battle. And its backstage, map 621, which plays that song: the
pest again, and an understudy whose song fills the ARAM beside it.
And the minefield, map 850: a lane per event that the hero walks onto and
that fires below him, a spider that goes to and fro, and a kite that flies
onto him. And the canvas, map 880, whose painter's words go over the painting
behind the map with no window, and the pier, 881, whose ferryman's go over
the grass, the sky and the dark.
And the infirmary, map 870: ten patients who take every sprite palette, and a
healer who counts a heart in the corner down.
And the quick-change, map 860: who changes graphic in a route of their own,
beside who stands still with each. And the flowerbed, map 861: more flowers that
open and close in a route of their own than the console has slots for. And the
hopscotch, map 862: a hopper in a pen whose every jump goes to a side drawn then,
one that jumps toward the hero, one that jumps away, and a mat that sends the
hero for a jump at random.
And the porch and the lobby, maps 900 and 901, the same room twice, whose crier
rings a bell as soon as it is shown: the lobby is the map the project names in
`[sound_effects] effects_uploaded_on_entry`.
And the concourse, map 920: the fair's crowd in the middle of the plain, whose
grid leaves no room in WRAM for all of their poses, and a wisp to fight. And
the attic, map 563, whose ground draws more distinct tiles than a tilemap
entry names, fused until it fits. And the storehouse, map 930, full of chests, red by
summer and brown by winter, which is a switch: two maps in the cartridge. And the
arboretum, map 940, whose trees are events, eight each, one per piece.

    src/                the game, as text: what to edit
      ditto.json, maps.json, db/, maps/MapNNNN.json
                        a Ditto exact dump, written by hand: liblcf's
                        names, enums by name, and every field that holds its
                        default left out. `rm2k/ditto/README.md` says the
                        format
      maps/MapNNNN.tiles each map's two tile layers, in Ditto's text: one
                        id per cell, aligned, under a comment that says
                        what the map is for
      RPG_RT.ini        the game's title, for RPG Maker and EasyRPG
    Battle/, ChipSet/, CharSet/, FaceSet/, System/, Sound/
                        the pictures and the sounds, from EasyRPG's RTP,
                        and two pictures drawn from them: `Winter.png`
                        and `Dusk.png`
    Music/              Vivaldi's MIDIs, the Mutopia Project's sequences
                        in the public domain, one of them with its
                        instruments changed
    Picture/, Panorama/, Backdrop/, Title/, GameOver/
                        the pictures that are ours, drawn by scripts
    Movie/              `Countdown.avi`, ours too: four seconds that
                        `tests/movie_clip.py` generates with `ffmpeg`,
                        each picture with its number drawn on it and a
                        beep with a flash every second
    AUTHORS.md          whose each picture is, its license and its link;
                        `tests/test_test_game_assets.py`, at the root,
                        fails if a picture has no line there
    LICENSE-CC-BY-4.0.txt
                        the license most of them are under
    advocate.toml       its cartridges, like a port's: `release`, with its
                        title, `test-vblank` with the vblank's probe,
                        `test-channel-7` with it too, for the bush and the
                        light,
                        `no-speed-keys` without L and R, `test-msu`
                        with everything in the `.msu` and `test-msu-rom`,
                        its twin, `no-ink` with the reading room alone,
                        whose boxes type no colour, `coloured-over-layer`
                        with the orchard and the bazaar, whose boxes do
                        and keep the layer above, `plain-window` with it
                        drawn with `Dusk`, a window over one colour, and
                        the outfitter's, whose shop has room for its
                        party, `labels` with two windows of
                        its own that write actors' names,
                        `status-and-order` with RPG Maker 2003's two
                        screens in its pause menu, `debug` with the
                        debug screen on START, from the outfitter's, and,
                        for the root's `just lint`, `lint` with the whole
                        game and the flags that change it, and
                        `lint-debug` with the debugging aids
    menus/              the custom menus `advocate.toml`'s `[menus]` names:
                        the camp's journal
    hub.toml            the meadow's hub: the guide's maps and the
                        tester's menus, which `python3 tests/hub.py`
                        writes into `src/maps/Map0001.json`
    tester/             the cases the tester runs, one JSON each, in a
                        case's format: the commands of a page
    cases/              the test pages the harness still injects, like a
                        port's: the probe cartridge's `terrace` and the
                        rest; page 0, `nothing`, the game as it boots, is
                        the tools' own
    justfile            making it, building it, testing it, delivering it
    tests/              its tests, in pytest, and their goldens
    data/               the dump `just game` makes: not versioned
    build/              what is made: not versioned

## Playing it

Everything the tests reach is reached by playing, from the title's "New
Game" —or "Continue", to load— and then the meadow, where the game starts:

* **the guide**, the signpost to the left of the hero: a teleport to each
  map —the lookout twice, once with its dispatcher on—, landing where its
  tests land;
* **the tester**, the board right below the hero, who faces it on boot: the
  cases, grouped —boxes, variables, events, maps, hero and keys,
  letters, battle, commands, party— four options a menu, the last one "More" when there are more.
  A case runs there, with the hero on the start cell, as the harness ran
  it at boot: the board calls its page on the shelf, an event with no
  graphic in the top left corner's bush;
  `branch-switched` is `branch` with its switch on;
* **the Way Home**, an item both hand out, which brings the hero back to
  the meadow from anywhere: the pause menu, then the items;
* on the erasure, **the keeper** in the corner wakes the statue's other
  page or starts the pacer.

A case leaves behind what it changes —a picture, a tint, the party—, as a
page of a game does: a reset starts clean.

A new case is a file in `tester/` and its name in a group of `hub.toml`,
and then `python3 tests/hub.py`, standing in `test-game/`; a new map, its line in `hub.toml`'s guide.
`tests/test_hub.py` is red until the meadow says what those two say.

**There is room for as many cases as are wanted**, with their commands in
their own file or on the map they go to, as reads best. The cases are the
meadow's bytecode, and past what the console decompresses into WRAM the
meadow's stays in the cartridge, where the only limit is a bank a page; the
build says when it does, "map 1: its bytecode is…", and nobody has to do
anything about it. What changes is that a page of the meadow that goes on
after its `Teleport` is then not carried to the new map, so **a test about
the carried page does not start its page on the tester**: its case turns on
a switch and teleports to a small map, where an event calls the page that
does the rest, as `panorama-swap` does on the islet, map 190, and the test names that map to
`from_wram`, in `tests/carried.py`, which fails saying the map and how many
bytes over it is.

**Every event page says its `move_type`**, `"stationary"` or whatever it is:
left out, it is RM2k's default, random, and the event wanders off its cell.
`tests/test_moves_said.py` is red for a page without it.

`just deliver "<what to look at>"`, with `SHARED`, leaves the build where
taro plays it; see the recipe.

## Making it, building it

    SOUNDFONT=<a .sf2> just test     # makes it, builds it and tests it
    just game                        # only makes it: build/game/, data/

The tests run in several processes, with `pytest-xdist`: half the machine's
threads, or what `PROCESSES` says —`PROCESSES=0 just test` is in series,
for `--pdb` and `-s`—.

From the repository's root, `just test-game` is the same `test`. The tools
come from the PATH, like for any game, and a worktree's `.local-tools/`
first.

`just game` makes the RM2k files out of `src/` into `build/game/` with
`advocate export` —with the pictures beside them: that folder opens in RPG
Maker 2000 or in EasyRPG Player— and imports them back into `data/`
with `advocate import`, which is what the converter reads, beside
`advocate.toml` like a port's dump; unlike a port's it is made, so it is not
versioned. Until 2026-12-20 it was `build/data/`, which `[paths] data` said. That they come back byte for byte is a test of `advocate`'s,
`the_test_game_comes_back_through_the_editor`. The editor can be used to
draw: what it saves, `advocate import --game-dir build/game` turns back into
`data/`, whose files are copied into `src/` by hand. They are the
resolved view, with every field written, and Ditto reads them the same as the
exact dump's: what is at its default can be taken out by hand, to keep `src/`
short. A map's `.tiles` loses the comment that says what it is for, which the
editor does not keep.

**`src/db/` may skip ids**, as each group took the numbers handed out to
it, and RPG_RT does not open a database whose lists have holes: `advocate
export` writes every list contiguous and in order of id, each hole an entry
as the editor leaves an untouched one. So what the editor saves, and what
comes back in `data/`, has them written out.

**The SoundFont** belongs to the machine and comes in `SOUNDFONT`, with no
default. Its samples go into the cartridge, so for the cartridge to be ours
to give away it has to be a free one: CI builds with FluidR3_GM, MIT. The
music tests ask that what they look at does not fit in the ARAM, and how
much each sample takes is the SoundFont's: with another one a case can
fit, and its test says so instead of passing —see
`tests/test_music_package.py`—.

**No RTP**: the cartridge is built with an empty `--rtp-dir`. Everything the
game uses is in this folder, so a missing picture is an error and not one
quietly found in somebody's RTP.

## Its tests

They boot the cartridge in a libretro core —snes9x, and bsnes, which starts
with garbage in WRAM— and compare what it draws against goldens, at 15 bits.
The harness is the tools' generic one, `rm2k-snes/harness/` at the
repository's root, and what is the test game's —where it is, the flags it
is built with, where its goldens are— is said once, in `tests/conftest.py`.
bsnes needs the patches in `rm2k-snes/harness/cores/`, which expose its WRAM
and the cartridge's SRAM among other things —the harness's README says what
each is for—; the CI workflow builds both cores, and its steps are how to
build them by hand.

They play it: each boots the game and reaches what it tests through the
hub, as a player does —`play.py`—, and only pokes the RAM where playing it
cannot be done or would take absurdly long, which it says on that line.

    hub.py, play.py     the hub written from `hub.toml`, and playing it:
                        the guide, the tester's menus, the Way Home
    carried.py          that a map's bytecode is in the WRAM, for the tests
                        of a page carried over its `Teleport`
    test_moves_said.py  every event page says how it moves
    test_hub.py         the meadow says what `hub.toml` says, every case
                        and every map is offered, and each map is reached
                        and left with the Way Home
    test_meadow.py      the meadow as it is reached, and the elder's message
    test_switches_past_1023.py
                        a switch past 1023 set, branched on and asked for
                        by a page —the meadow's invisible event at (1,1)—
    test_leader_name.py `\N[0]` before and after the party is reordered, a
                        renamed actor's `\N[n]` and the menu with its new
                        name, and the rename through a save and a reset
    test_joins_by_a_common_event.py
                        Rook, whom only common event 80 puts in the
                        party, called from 79 that a case calls: he leads
                        and is drawn, and the battle's band names him
    test_menu_faces.py  Ada to Jo, ten actors with a face each, more
                        than the menu's bank held: the menu with the last
                        four, and the slot screen with three saves and
                        six different faces
    test_nested_calls.py
                        a chain of six CallEvents —the invisible events at
                        column 18, and common event 1— that returns to each
                        caller and goes on, with a parallel page running
    test_lossy_colours.py
                        the garden and the showcase as they are reached:
                        what the console draws where it merges colours a
                        little and where it merges too much
    test_fed_picture.py the reel, a big picture four screens tall shown
                        below the screen and taken up for ten seconds, back
                        down in one and up again in two tenths: the layer
                        fed row by row as it scrolls, a line at a time
    test_big_past_the_edge.py  big pictures moved up and down past the screen
                        and back: what goes by an end of the layer is
                        nothing, on every line of every tick
    test_faces.py       `ChangeFaceGraphic`: a box with Actor1's face on
                        the left, one on the right and mirrored, one that
                        keeps it, one with another face, and one after it
                        is cleared
    test_empty_map.py   the clearing, a map with no events, reached by a
                        Teleport: it arrives and draws
    test_key_long_form.py
                        `KeyInputProc` with RM2k 1.50's ten parameters,
                        the four directions one by one: the action key,
                        cancel and down read into a variable
    test_actor_stats.py `ControlVars` from an actor: the Hero's level,
                        experience, attack and defense with the Sword and
                        his weapon and shield; Bram's level, who never
                        fights; and the experience saturating at the word
    test_big_maps.py    the plain, 200x200, whose grid goes one byte a
                        cell and past the first 32 KB: two walks across
                        where it changes bank; and the vast, 330x200,
                        which fits no way and is left out, so its Teleport
                        is the box
    test_terrace.py     a transparent box in the middle over the terrace's
                        scrolling panorama, with walkers under its lines:
                        on which vblank line each line goes up, on the
                        `test-vblank` cartridge's probe; that nothing
                        reaches the screen while it is drawn, on bsnes's
                        accurate PPU with the display-access audit
                        (`AUDIT_CORE`); and what it looks like
    test_grove.py       boxes without their window over the grove's layer
                        above and animated water, under a sepia tint: that
                        the window's writes end three lines before the
                        vblank's last, on the `test-vblank` cartridge's
                        probe; that with the vblank full a box goes up
                        under forced blank past the ceiling, and every
                        write lands on the audit core; and what it looks
                        like
    test_channel_7_kept.py
                        that a vblank past its end, with a pose uploaded in
                        it, leaves a light in the dark and the hero's feet
                        in a bush as they are, on `test-channel-7`
    test_panorama_swap.py
                        the lookout's `ChangePBG` from its night sky to a
                        dawn while a page carried from another map waits:
                        the picture before and after, and that the carried
                        bytecode comes through the swap byte for byte
    test_panorama_in_the_save.py
                        the observatory's sky, which scrolls on its own,
                        saved at its save point and loaded where it was
    test_message_window.py
                        `MessageOptions` on the reading room: the notice
                        board's six places, the low sign's box moving out
                        of the hero's way, and the choice and the number
                        that follow the window
    test_arrow_and_bar.py
                        the arrow of a box waiting for a key, and its
                        blink; a choice's bar, without the window and
                        wrapping; and the bar beside a face on each side
    test_message_layer_above.py
                        the grove sign's boxes without the window over the
                        layer above, untinted and under a sepia
    test_plain_window.py
                        the notice board's boxes over a window of one
                        colour, on `plain-window`: one line of background
                        under all four
    test_change_system.py
                        the wardrobe's `ChangeSystemGraphics`: the window,
                        its bar and its arrow with dusk's System, on both
                        cores, the System through a save and a reset, and
                        a box with a face right after a change, in the
                        face's colours
    test_message_frames.py
                        the puppet theatre's messages, framed with pictures
                        that the converter makes the window: a box with a
                        choice and a number in it, the game's own window
                        with the frame down, and the frame again; a frame
                        over its fill at the middle; one over a big picture;
                        and a box too small to be one, which stays a picture
    test_panorama_behind_messages.py
                        the easel's messages over a painting that is BG2:
                        the painting beside a frame, beside a face and
                        beside the letters of one without its window, and
                        swapped with the box up; and what the copy costs
    test_message_portraits.py
                        a speaker's portrait beside those messages: a picture
                        in the footlights, and the message's face in the full
                        house, whose crowd leaves it no palette
    test_variable_in_text.py
                        `\V[n]` in a box and in a choice against the number
                        written, and `\\` drawn
    test_long_book.py   the library's page that crosses a bank of the text
                        block, and the one past it, drawn as the first;
                        which they are is read from the cartridge, through
                        `text_block.py`
    test_choose.py      the parlour's choices: the cursor, where each
                        option jumps, a cancel to an option, past them,
                        and the editor's cancel branch
    test_talk.py        the parlour's talks: the ninth in a row, a page
                        whose switch is off, a still one turning from each
                        side, after a route and not with its facing locked
    test_shared_call.py a page that calls a shared common event goes on
                        after a parallel jumps to another map in the
                        middle of its choice, from home and carried
    test_counter.py     the scoreboard's counter, `[events] counters`: 99,
                        two misses through common event 11, 7 with no
                        tens, a black tint it does not take, and gone on
                        the next map
    test_substitution.py
                        the back room's lever swaps the plank floor for a
                        stone and back, and the crowns for the big tree's
                        top, against a pull that swaps each for itself:
                        all of it on one frame
    test_walkers.py     the square's two whom a route walks, and the fair's
                        first, in a cache of slots: each turns to the hero
                        in its own slot, in its own figure, and back
    test_caught.py      the playground's catcher, whose own route walks up
                        to the hero: it waits between one bump and the
                        next, and he walks away from it
    parlour.py          how the parlour's tests walk to whom they talk to
    sheet.py            which pose a drawn character shows, by its
                        silhouette against its CharSet's cell
    test_compositor.py  a line length that cannot be, made up in RAM: the
                        compositor cuts the line and writes nothing past
                        its buffer
    test_screen_letters.py
                        Latin-1 on the text screens: Zoë's name in a box,
                        `\N[0]`, and on the menu; the Poción Ácida on the
                        items screen, in a shop and in the battle's item
                        list, against the Avispón

And the first ten that came from A Blurred Line's `tests/rpgmaker/` on
2026-11-22, with their cases rewritten on these maps —phase 2 of the
research—. They ask the ROM's RAM, not the screen, so they have no goldens:

    test_variables.py   `ControlVars`: the operations, the random numbers
                        against the xorshift, the branch by variable both
                        ways, a character's place on RM2k's screen, the
                        word's ceiling, an item's count, and the
                        variables through a save and a reset
    test_conditional.py `ConditionalBranch`: the branch that runs with its
                        switch turned on before the page, and the ones
                        skipped, after which the page goes on
    test_labels.py      `Label` and `JumpToLabel`: backwards, forwards, to
                        one that is not there and inside an `else`
    test_jump_into_a_body.py
                        `JumpToLabel` into a body that is not its block's
                        last, from inside another: a branch's, a choice's
                        option, a battle's victory
    test_key.py         `KeyInputProc`: the number of each key, the edge
                        and not the button held, and cancel winning; and
                        Select, which is Shift, pressed and held
    test_speed.py       the pad walks at the speed a route left, to the
                        pixel, and the speed travels in the save
    test_speed_keys.py  L and R raise and lower the hero's speed, which is
                        not RM2k's: frames per cell, the caps, a teleport,
                        a route that changes it, and a box open
    test_jumps.py       the budget of chained teleports comes back with
                        control; the lookout's dispatcher sends the hero on
    test_terrain.py     `StoreTerrainID` on the showcase's first four
                        tiles, which its ChipSet gives four terrains
    test_terrain_damage.py
                        the marsh's swamp takes its damage from each actor
                        as the step begins, with a red flash, and spares
                        whoever wears the Wading Boots
    test_input_number.py
                        the marsh's gate: `InputNumber`'s digits under the
                        box, the pad wrapping round, 35421 in a branch, and
                        100957 saturated
    test_same_door.py   the doors' door to the same map keeps what moved
                        when it opened, there and back
    test_own_action.py  the action key looks at the hero's own cell for an
                        event above them, and not at the one in front
    test_counter_reach.py
                        the action key across a counter: behind one, two
                        and three tiles the keeper answers, behind four
                        not; and through a `TileSubstitution` that swaps
                        a counter for a tile that is not one, both ways
    test_camera.py      the patchwork's window in the VRAM against the
                        camera, two rows or columns a tick

And on the same day, for what no test of A Blurred Line looked at:

    test_erase_event.py `EraseEvent` on the erasure: a statue on the
                        hero's layer that erases itself is not drawn and
                        lets the hero through its cell, its foreground
                        page goes on, it stays erased over a jump to the
                        same map and comes back when the map is loaded
                        again; and a parallel page that erases its walking
                        event stops there, does not start again and leaves
                        it still and not drawn
    test_animation_flash.py
                        a battle animation on the anvil's still events
                        drawn with a ChipSet tile —one on itself, one
                        named by id— flashes them and not the hero

And on 2026-11-29, the music, from A Blurred Line's `tests/rpgmaker/`, on
the bandstand, map 41, and its lawn, shed and hall —42, 44 and 45—; and
the MSU-1 path of a game that needs it, on the `test-msu` pair:

    test_bandstand.py   a map's song as it is entered, with its samples and
                        at the volume of its properties, the same song into
                        the next map and into one that leaves the music to
                        an event, not started over, another at its own
                        volume, and the level through a save; the
                        fiddler's `PlayBGM` at half volume, faster, softer
                        without restarting and fading in, and the singer's
                        same song twice
    test_song_fade.py   a `FadeOutBGM` lowers the song and not the sound
                        effects, and a sound effect on the meadow, with no
                        music, is heard: the core's audio
    test_music_package.py
                        how a map's audio package goes up beside what
                        plays: whole after jumps with the music silenced,
                        completed by the next `PlayBGM`, an exit song and
                        an apart one uploaded alone, and the sound effects'
                        shared places; and since 2026-11-30 the flautist's
                        song, which does not fit with the shed's package,
                        uploaded into the gaps without moving what is up
    test_msu_required.py
                        `test-msu` without its `.msu`, or with another
                        build's, shows that it is missing and does not
                        boot; with its own, it boots
    test_msu_twins.py   `test-msu` against `test-msu-rom`: the boot, a
                        battle and the bandstand's music
    test_msu_load.py    every map of `test-msu`, loaded from the `.msu`,
                        byte for byte against what the converter left in
                        `raw/`

And on 2026-11-29, the title, saving and the empty party, from A Blurred
Line's `tests/rpgmaker/`, where the 4bpp title and the empty party had
cartridges of their own, and the Game Over picture and a custom menu,
which only that game had:

    test_title.py       the title: its picture at 4 bits, "New Game" on the
                        meadow with the clock stopped until then,
                        "Continue" greyed without a save and lit with one,
                        each of the four slots loading its own, the slot
                        screen with the party's faces, the way back from it
                        in mode 1, the map after it in mode 3, and
                        "Shutdown" black for good
    test_save.py        the camp's save point: the slot chosen and no
                        other, cancel, the switches and a locked hero
                        through a reset, the four slots in the SRAM, the
                        slot screen's goldens, and down held there; and
                        a page that saved going on after loading, on its
                        map and after a teleport
    test_irq_while_loading.py
                        "Continue" with the music's IRQ forced at each call
                        of the way into the game —`forced_irq.py`—, with
                        the MSU-1 and without
    test_irq_over_a_fade.py
                        a song asked for while another fades, on the
                        interlude, map 210, with the IRQ forced as it
                        starts and the MSU-1: it plays at its own volume
    test_song_hold.py   a map's song held until its events have run in the
                        black, from another map and from the title, with
                        the IRQ forced at each call, the MSU-1 and without:
                        nothing of it is heard, and the bandstand's track
                        plays from its first sample
    test_shared_song.py a song the map and the battle share goes on into the
                        battle and back, with the MSU-1 and without; one that
                        is fading out, or whose samples leave no room for the
                        package, starts over
    test_save_slots.py  a torn slot, and a save from another build, on the
                        slot screens
    test_repeat.py      a held arrow in the pause menu, 23 frames and then
                        every 4
    test_game_over.py   `GameOver`: the database's picture, and A back to
                        the title; the same screen from the arena's
                        Reaper, a battle lost with no defeat handler, and
                        from the Hexer's field, a random one lost; the
                        Mourner's, lost with a handler, goes on; and
                        `ReturntoTitleScreen`, which skips it
    test_custom_menu.py the camp's journal, a custom menu: its option, its
                        subjects, tabs and pages, a portrait, a table and a
                        grey tab, and the same screen from the Journal item
    test_empty_party.py the party emptied: the hero not drawn and walking,
                        Wren joining and drawn, the menu greyed, and a save
                        with nobody
    test_items_past_255.py
                        items 42-300, written by a script: the camp's junk
                        dealer sells most, so the cartridge carries 264 and
                        the last are past a byte; the items screen, the
                        pedlar's shop and the equipment screen with them
    test_debug_screen.py
                        the debug screen on the `debug` cartridge: a
                        switch that changes Wren's page, a variable by one
                        and by ten, each step's speed and seeks, scrolling
                        that never blanks, every range with quads and the
                        `.msu`'s bytes, the menu without the `.msu`, the
                        state's switches and the PPU's counts, and what
                        Select is, Shift or phasing
    ppu_objects.py      how many objects and slivers the PPU takes on a
                        line, from an OAM: A Blurred Line's, copied
    test_pause_menu.py  the pause menu at the camp, with the party and the
                        barrel's gold: its goldens, the clock stopped,
                        saving from it, the night watch's permissions, B
                        halfway through a step, the HP the fire-eater left,
                        a map with a panorama in BG3 as it was after it, and
                        End Game, "Yes" back to the title
    test_items_screen.py
                        the items screen with the camp's stores: its
                        goldens, the Way Home used and not used up, the
                        grey Ladle, the Herb Tea's actor choice, the list
                        scrolling, frame by frame, and an arrow held over
                        the heap's long list
    test_equipment.py   Wren's equipment: who to equip on the menu, her
                        slots and lists, a knife taken, the two-handed
                        spear and the shield, the empty line, the colours
                        of what would result, the save, and every frame of
                        each press
    test_shop.py        the pedlar's, the armourer's and the junk dealer's
                        shops: each mode against its goldens, the two-line
                        re-greeting, selling and buying past the list's
                        window, every switch frame by frame, and the
                        opening on a whole frame
    test_shop_party.py  the shop's party window at the outfitter's, on
                        `plain-window`: who greys out, the arrows, the "E"
                        and the walk
    test_skills_menu.py Skill with the camp's four: the lists, the scroll,
                        a description in two lines, the grey ones, switch
                        skills and their common event, heals in RM2k's
                        range on one, on the party and on oneself, and a
                        revive
    test_medicines.py   medicines, a special item, an item of three uses
                        and a material, from the menu, with their actor
                        choice; who casts the special item, told by a heal
                        that rolls nothing; a pill's agility in a battle
                        and in a save, and no material in the battle's list
    test_party_panel.py the menu's party of four scrolling a row, and the
                        party's conditions where the rows say Normal
    test_skills_weapons.py
                        Wren's Field Dressing carries Cut, as her knife
                        does: grey without it, in the menu and at the wasp
                        nest's battle, white with it
    test_status_and_order.py
                        Status and Order, on `status-and-order`: each of a
                        party of four —one dead, one poisoned—, one alone
                        with the longest name, left and right frame by
                        frame, an order canceled, started over and taken,
                        and who leads the menu, the map and a battle then
    test_two_encounters.py
                        two random battles on the arena's field, each
                        enemy starting whole
    test_menu_after_battle.py
                        the menu after the arena's sentry draws the HP the
                        battle left
    test_shop_branches.py
                        the tinker's two shops, `OpenShop` with its
                        "bought" and "did not buy" branches: leaving,
                        buying and selling

And on 2026-11-29 the walking, routes and jumps ones, from A Blurred Line's
`tests/rpgmaker/`, where they ran on its map 6 from test pages. Each is a
case of the board that sets the yard's case variable and goes there; the
yard's director, an autostart event with a page per case, runs the rest on
arrival, so that the converter sees what they name —the yard's events, the
graphics a route changes to— on the yard:

    arrival.py          a yard case chosen and its arrival waited for, from
                        where the ticks are counted as A Blurred Line's
                        harness counted them
    test_routes.py      `MoveEvent` on the hero and on the walker, the ghost
                        and the keeper: the steps, jumps, phasing, the
                        frequency and the speed, the animation stopped,
                        `face_hero`, the diagonals, command 34's graphics,
                        `ChangeEventLocation`, `HaltAllMovement`, a box
                        over a scrolling yard, the mat stepped on at a
                        route's end and with the pad, and the chest that
                        stops a hero a route left phasing
    test_route_turns_and_diagonals.py
                        the hero's diagonal steps —both L's and where they
                        end up facing—, forward, the relative turns on the
                        hero and the walker, the random step, and what looks
                        at the hero on the hero
    test_routes_moving_away.py
                        the walker's random step, moving away and facing
                        away from the hero
    test_locked_direction.py
                        a hero locked by a route turns neither with the pad
                        nor with the steps and talks where they tried to go;
                        the cart, a fixed graphic, does not turn with one
    test_blocked_jump.py, test_stuck_jump.py, test_jump_speed.py,
    test_jump_in_place.py
                        a jump that cannot land still turns, one that ends
                        a route lands, how long it lasts at each speed, and
                        a hop in place on a bush, the hero's and the
                        hopper's
    test_hidden_hero.py `PlayerVisibility`: hidden, and back
    test_picture_turns.py  the slides: three pictures the sprite bank has no
                        room for at once, each uploaded when it is shown in
                        the tiles of the one before, and one shown by a page
                        that jumped to its map
    test_gallery.py     the gallery's pictures, `Caption` and `Rec`: two at
                        once, `MovePicture`'s tone and transparency, by
                        variables, stuck to the map while it pans, and back
                        from a battle and from the menu; and the Postcard,
                        an automatic common event whose pictures are a set
                        the cartridge shares, shown on the clearing; the
                        Snapshot, whose set only an item that is given asks
                        for; the Tag, two common events with one set; and
                        the Locket, whose item nobody gives, with none
    test_hud.py         a health in the corner, which `[graphics] hud` puts
                        before the characters' colours: on the infirmary,
                        whose patients take every sprite palette, each heart
                        goes up alone when it is shown, and is back after
                        the menu
    test_big_pictures.py the big ones, on BG1 in mode 1, ours drawn by a
                        script: a noisy landscape zoomed to nothing in mode
                        7, with and without a song fading, one taller than
                        the screen scrolled, a sunrise's tone from black,
                        the waves under a box, and the yard left the same
                        after one; and the common events': the Handbill,
                        which a switch starts, and the Placard and the
                        Ticket, which only a call does; the rostrum's, two
                        calls deep; and the Rounds, six of them
    test_pieces.py      a big picture with pieces over it, the satchel: two
                        common events, 360 and 361, open it with a strap
                        always over it and a rope, a lantern and a flower,
                        put the spade in the rope's place, close it and open
                        it with the spade alone; and the screen comes on
                        with every piece up
    test_grown_pictures.py  on the greenhouse, a picture that grows, shown
                        at the size it is seen best at, and one at 300 %,
                        enlarged when converting
    test_pan_axes.py    `PanScreen` against RM2k's model, the camera tick
                        by tick: an up without a wait and a right are one
                        diagonal, two on one axis add up at the last speed,
                        and a pan leaves the map's edge on its first frame
    test_route_transparency.py a route's 40 and 41 on four tile events of the
                        window, map 32, which fade into its starry
                        panorama, and on the hero
    test_teleport_against_rm2k.py a `Wait` and a `Teleport`'s fade, lap after
                        lap on the window, against what the 2015 RPG_RT
                        does under Wine, measured from a video
    test_remembered_place.py `MemorizeLocation` and `RecallToLocation` between
                        the yard and the promenade —a fall by variables,
                        there and back, a missing map— and the remembered
                        song
    test_sound_in_route.py command 35, a sound effect inside a route, on the
                        hero on its step, on the walker, and not inside a
                        jump
    test_promenade.py   the hero standing under the layer above, with
                        walkers just past the bottom of the screen and
                        behind a sign on the layer above; and halfway along
                        a walk, by the water and the animated tiles on the
                        step they change on, and on the yard mid-scroll

And from A Blurred Line's events and commands, from 2026-11-29, on the
workshop:

    test_chained_boxes.py
                        the Still's two boxes of four lines, a map's own
                        text: the second found past the first in the
                        block, and started by the A that closes the first
    test_chest.py       a page's conditions by a variable and by an item:
                        the chest is not there, closed, or open with the
                        Key
    test_variables.py   (two more) a character's map cell, the hero's and
                        an event's after a route, and `ChangeEventLocation`
                        with the cell in two variables
    test_flash.py       `FlashSprite` on the Mover, which his Twin shares
                        —the divergence of a flash on someone else's
                        palette—, and two flashes that overlap: the one
                        that ends leaves its event as it was
    test_tint.py        `TintScreen` black, grey and past 100, and
                        `FlashScreen`'s lightning
    test_pan.py         `PanScreen` two cells and back, waited for; a
                        return with nothing to do takes no tick; the rain
                        goes with the camera
    test_shake.py       `ShakeScreen` at its furthest each way: weak,
                        strong, against the map's corner and in the rain
    test_battle_animation.py
                        a battle animation on the map: the Flare's screen
                        flashes, and the Blow drawn on the hero, on the
                        Mover, on the Spot —an event with no graphic— and
                        `global`, standing and with the camera moving,
                        with its empty frames drawing nothing; a box
                        opening over it, whose lines the Blow's rows wait
                        for; and the Flare at its size, on the monitor's
                        four rows of blocks and on the depot's, which are
                        in the sprites' second name table
    test_timer.py       the timer's digits running, one that goes off on
                        the tick after its last second without showing
                        00:00, and one set from a variable
    test_box_waits.py   a box closed by A, with the pad held not moving
                        the hero; one that closes on its own after one
                        and after three pauses; `\.`, `\|` and `\!` in the
                        middle of one; and `Wait`, two seconds to the tick
    test_branch_on_items.py
                        `ConditionalBranch` on the Key carried, on what
                        Fen —actor 13, in no party— wears and on what
                        skill he knows, and on who is in the party, each
                        both ways
    test_name_screen.py
                        `EnterHeroName`: Bram's and Rook's names typed on the
                        name screen with the pad —the arrows, the limit,
                        cancel, the button with nothing typed, the name
                        there already—, and what is typed in a branch, a
                        message, the menu and its screens, the slot screen,
                        a battle, and after loading
    test_branch_on_a_name.py
                        `ConditionalBranch` on an actor's name: Hero's and
                        Una's as a `ChangeHeroName` leaves them, and Fen's,
                        whom nobody renames
    test_branch_on_direction.py
                        `ConditionalBranch` by a character's direction:
                        an event as its page draws it and after a route
                        turned it, one with no graphic, and the hero
    test_transitions.py `ChangeScreenTransitions` before a `Teleport` to
                        the workshop: the mosaic and the zoom halfway down
                        and up, and the cut and "none" to erase and to show
    test_erase_screen.py
                        `EraseScreen` and `ShowScreen`: the black that
                        stays with the page running, a jump to the garden
                        that loads in the black without showing it, and
                        the mosaic halfway down and up
    test_tint_wait.py   `TintScreen` with "wait" waits as long as it
                        lasts, and a route of the hero runs meanwhile
    test_tint_fade.py   `TintScreen` over a second walks its four values on
                        RM2k's straight line, frame by frame, and halfway
                        the screen is neither the map nor the tint
    test_refresh_with_autostart.py
                        with the Director's autostart running, the Called
                        shows on its switch and the Uncalled does not
    test_carried_autostart.py
                        a page carried to the bedchamber, map 90, turns
                        on the Waker's autostart, which runs when it ends
                        and asks for Bram's level both ways
    test_party_state.py what a page changes of the party and no pixel
                        shows, each through a saved game: the inventory
                        capped at 99 and at 0, the gold by a variable, its
                        branch both ways on equality and its clamp, the
                        Hero's CharSet across a teleport, and Fen's Sword
                        to and from the inventory, Ember learned and Spark
                        forgotten
    test_change_hp.py   `ChangeHP` that adds and subtracts, lethal or not
                        and by a variable, on actors in no party;
                        `ChangeSP`; Death removed, which leaves 1; and
                        `FullHeal` of the party, which heals nobody else
    test_full_heal_after_losing.py
                        `FullHeal` in the defeat handler of a battle lost
                        on purpose fills the team's HP and SP and nobody
                        else's, and the strip's next encounter is fought
    test_party_conditions.py
                        Poison and Blind on the map, `IsActorConditioned`,
                        a won battle that keeps Poison and drops Blind, a
                        fall's purge and `FullHeal`
    test_medicine_conditions.py
                        the Antidote from the menu, spent only if it was
                        of use, the skill Cure from the menu and its SP,
                        and in battle the Antidote and the Remedy offered
                        and curing, each with its condition's line
    test_event_experience.py
                        `ChangeExp` and `ChangeLevel` on the arena's team
                        against RM2k's rules, the level-up message's lines
                        and its look, and one page per actor
    test_map_permissions.py
                        what a map of the tree allows, resolved over its
                        parents into the ROM's table: the vault forbids
                        saving and escaping on entering it, a map that
                        allows gives back what a page forbade, a jump to
                        the same map keeps it, and so does loading a save;
                        and a parallel common event that allows saving
                        gives it back on entering the vault
    test_parallels.py   the list of parallel events follows the active
                        page: the vault's Sentry and Spy leave it and
                        come back as the Lever turns their switches; and
                        the street's fourteen parallels keep the frame
                        while the hero walks and the camera scrolls
    test_automatic_commons.py
                        an automatic common event starts on the tick its
                        switch is turned on: by a page, by the hero's
                        route, by a parallel page, and by a page that
                        saved the game, after loading it
    test_parallel_commons.py
                        parallel common events that only read switches
                        and write the save permission, one without a
                        switch: run when what they read or write changes;
                        and the errand, frozen at its cursor with its own
                        switch off, and resumed there
    test_parallel_effects.py
                        the belfry's bell, rung again before it ends,
                        takes the free voice and the last ring ends whole;
                        and the drizzle's chime sounds on the street, in
                        whose package it goes because the guide turns its
                        switch on right before the teleport there
    test_autofire.py    X held is A's autofire, which RM2k does not have:
                        five boxes closed, four frames on and four off,
                        the real A wins, and releasing X at any phase

And A Blurred Line's battle tests, from 2026-11-29, fought in the arena:
`battle.py` drives the battle —the fighters, the modes, a step at a time—
for them.

    test_encounter_rates.py
                        the quarry's rubble, worth 250: the ROM's
                        accumulated rate and row against RM2k's rule on
                        every step, through a battle on the rubble that
                        seeds are tried until one brings
    test_inn.py         the Inn: a place battle whose backdrop the ROM
                        does not carry, what a battle leaves of
                        `GRID_TOP`, and `ShowInn` with 15, 5 and 4 gold
    test_encounters.py  the random encounters: the strip's battle on the
                        first step, the arena's field on the step its seed
                        gives, and its screen; the drummer's
                        `ChangeEncounterSteps` of 10 and of 0, the arena's
                        8 back on entering it again, and the command on
                        the meadow, which has no troop
    test_battle.py      the Sentry's battle: the HP and SP the team starts
                        with, every action's books and range, the
                        critical, the skills —damage, switch, healing,
                        parameters—, the handlers, fleeing, the averages
                        of thirty hits, the menu's order, and Pell, who
                        knows no skill
    test_battle_screens.py
                        the screens: the Swarm over the backdrop its
                        encounter names, a target, the Sentry over the
                        arena's, the items, the skills, and the arena
                        given back after a battle; the battle's texts are
                        past the 255th, as in a big game
    test_battle_items.py
                        the items in battle: which the list offers, the
                        Potion, the Elixir on the fallen, the SP
                        medicines, the Miracle Drop and the Oil nobody in
                        the team can drink
    test_battle_items_rm2k_lets_use.py
                        a medicine that heals nothing is spent, one that only
                        removes death raises with 1 HP, and a switch item is
                        answered by the troop that turn
    test_battle_lists_open_where_left.py
                        the items' and the skills' lists open at the last place
                        A was pressed on: the party's, and each actor's own
    test_battle_attributes.py
                        a weakness or a resistance multiplies a weapon's
                        hit and a skill's, and Heat Barrier shifts a rank
                        for the rest of the battle
    test_battle_special_items.py
                        a special item casts its skill without the SP, for
                        the actors its `actor_set` lets use it
    test_battle_skill_results.py
                        the lines under a skill's or an item's: a damage,
                        a recovery, three lowerings and a condition, and
                        a kill that lowers nothing after it
    test_battle_attack_results.py
                        the line under an attack's: a miss, a hit of zero
    test_battle_switch_skills.py
                        a map's switch skill grey in battle, and not chosen
    test_skill_costs.py a skill of 100 SP or more, with its three digits, in
                        the battle's list, the menu's and the actor choice
    test_battle_weapon_past_255.py
                        a weapon past the 255th item hits as RM2k says
    test_battle_audio.py
                        the battle's song and the victory's, the Bard's
                        song back after the battle and with an MSU-1
                        track, the Piper's `ChangeSystemBGM`, a sound
                        effect for each kind of hit, and the Drainer's HP
                        and SP through the camp's save
    test_battle_messages.py
                        the messages split at the spaces, and the Medic's
                        Elixir message and the Oracle's Sense on the screen
    test_troop.py       the Oracle's: Sense and Absorb, switch skills whose
                        pages swap them, teach, count and say what the
                        database says, and a page met all along that runs
                        once a turn
    test_troop_events.py
                        pages by HP that show hidden enemies, a hidden one
                        neither a target nor counted for winning, a turn 1
                        page with its sound, shake and long box, and a
                        turn page every three turns
    test_troop_systems.py
                        the annex's Trial: a summon in the summoner's
                        slot and a common event that undoes it after the
                        battle, an actor's HP in a variable, a lethal
                        `ChangeHP`, an enemy's HP, the party raised, and a
                        radio that equips, heals or plays a tape's song
    test_battle_flash.py
                        a troop page's flash over the scene and not the
                        windows, how long it lasts, its goldens, and the
                        Captain's tint and `TerminateBattle`, after which
                        the map's page goes on
    test_battle_conditions.py
                        `ChangeMonsterCondition`: Charm, an enemy that
                        hits its own side until it breaks free, and the
                        Barbs, its parameters halved, with their goldens
    test_victory.py     what the victory tells: the experience, a page per
                        actor that levelled up with its skills, over two
                        pages when they do not fit, the gold and the items
                        dropped, and the item cap
    test_experience.py  experience and level: the starting ones, to the
                        living alone, the caps, `FullHeal` at the current
                        level, the save, the battle's parameters at the
                        current level, the skills of each level passed, and
                        the menu and the slot screen's goldens
    test_battle_scene.py
                        the scene the console composes, with a battler gone
                        from the middle of three and all of them, a skill
                        that hits many, and an enemy that chooses by rating
    test_battle_fade.py the battle's transition: black over the audio's
                        load on the way in and out, and the same mosaic
    test_long_list.py   the Scholar's: Kael's skills past the window, which
                        scrolls just enough, and A chooses the one marked
    test_bush.py        the thicket: on a map past palette 3 the hero's
                        feet are mixed by their place on the screen, on his
                        own, under a message, beside someone and above

And on 2026-11-30, the MSU-1 tracks and the `.msu`'s sound effects, from A
Blurred Line's `tests/abl/`, where they ran on test pages of its `release`:
on the meadow's tester, the bandstand, the yard and the kiosk, map 55, on
`release` with its `.msu` and its tracks beside it —`msu_card.py`—. Since
then `release` builds with its tracks, rendered from the game's MIDIs with
the same SoundFont:

    test_msu_tracks.py  a `FadeOutBGM` stops the track and the effect after
                        it is heard, the singer's same song twice does not
                        restart the track, the fiddler's `PlayBGM` at 50
                        lowers it to a quarter, and the bandstand's theme
                        loops with no gap: the core's audio
    test_msu_effects.py the kiosk's speaker's effect whole and at its rate
                        from the `.msu`, with its control; a route's effect
                        on the yard the same; another build's `.msu` not
                        read; one outside the package with the cartridge's
                        pitch; and the jukebox's three effects at once, the
                        third on one of the voices the music does not use

And on 2026-11-30, the engine's paths A Blurred Line found on maps no
playthrough of it reaches, which its tests reached with test pages: on the
cloister, the chapel and the wings, maps 56 to 58, and on `nobody`:

    test_cloister.py    the hero standing and walking until a wall each
                        way, past an empty autostart page; and arriving
                        there tinted, sent by the wings' stage manager
    test_baked_doors.py the chapel's door walked onto with the pad, and the
                        way there and back: each map's cells drawn into its
                        background are its own
    test_nobody_leads.py
                        an autostart takes out Nobody, who has no picture,
                        and brings Alda and Ivo in: the hero is Alda
    test_jump_through.py
                        a route that walks through walls jumps onto one
    test_marchers.py    two still marchers with empty pages step in place
                        from one slot
    test_stepping_by_the_page.py
                        a page stops who stepped in place, or starts who did
                        not, its twins left as they were, with a fixed
                        graphic, walking, through a route and after it, and
                        more at once than poses or route slots there are
    test_route_at_the_page_s_speed.py
                        a route forced on an event goes at its current page's
                        speed, with a route slot before the page or after it
    test_dressed_through_a_battle.py
                        what a route's command 34 and its turns gave is there
                        after a battle, with a route slot or without one, and
                        who turned to the hero to start it is still itself
    test_forced_route_kept.py
                        a page that comes under a forced route leaves it
                        walking, and `ProceedWithMovement` waiting for it;
                        and the page's walk keeps the route's speed
    test_page_route_retries.py
                        a page's own route that retries a blocked step goes
                        on retrying it after a forced route
    test_colours_of_the_poses_seen.py
                        a character's fifteen colours come from the poses its
                        pages and routes can show, and not from the rest of
                        its block of the CharSet
    test_parallel_changes_its_page.py
                        a parallel page that brings another of its event stops
                        there, and goes on if it is left with none
    test_parallel_starts_over.py
                        a parallel page that goes and comes back starts over,
                        and the menu, a battle and a teleport to the same map
                        do not make it
    test_unlocking_a_fixed_page.py
                        the facing a route unlocks stays locked on a page
                        that fixes it
    test_a_page_that_fixes_the_facing.py
                        a page that fixes the facing turns who it comes to,
                        though it draws the same as the one before
    test_a_next_page_that_answers_nobody.py
                        and one with no commands leaves facing the hero who
                        talks to him
    test_parallels_wait_for_a_box.py
                        a parallel's teleport, battle, shop, inn, save, name,
                        menu or erase waits for another parallel's box to
                        close
    test_back_in_one_frame.py
                        after a picture over the screen and after a battle, every
                        character is itself from the first frame that is lit, also
                        on a map with more of them than sprite slots
    test_a_box_over_a_wait.py
                        a parallel's box over a page's wait answers the pad at
                        once, and the wait counts under it
    test_moved_from_another_map.py
                        who only a page of another map moves, after jumping
                        to it, walks and turns with its own poses, wears what
                        the route gives it, and is not left in the background;
                        and the hero, what a route gives him right before
                        the jump
    test_a_forced_route_takes_a_walker_s_slot.py
                        an event a page sends moves though every one the
                        console walks at once is taken by who walks at random, and
                        who goes through walls still does without its slot
    test_screen_hole.py a black picture with a hole shows the map through it and
                        leaves the rest of the screen black, under a message, a
                        big picture over it, the menu, a fight and a teleport
    test_a_tile_event_walks_off_its_cell.py
                        an event drawn with a tile that blocks steps off its
                        own cell, and not into someone on the hero's layer
    test_page_right_after_a_route.py
                        a page that comes right after a route, on the same
                        tick, gives it its frequency, and one that comes
                        right before does not
    test_page_under_a_route.py
                        a page that does not walk by itself, coming under a
                        forced route, brings its frequency, its facing lock
                        and its layer, and a route sent on the same tick
                        starts after it
    test_touch_in_front.py
                        a touch page on the hero's layer, triggered with A
                        and by bumping, from the cell in front
    test_touch_mid_step.py
                        the event's touch from another layer, in the middle of
                        whoever's step it is, as RPG_RT fires it: a teleport, a
                        message and a route found there, and a spider crossed
    test_own_route_operands.py
                        a page's own route that changes its event's graphic,
                        hides it, or dresses one whose page draws nothing, and
                        one that plays a sound and one that fades its event
    test_nobody_drawn.py
                        a map where nobody is drawn keeps its VRAM: no
                        sprite tiles is not a DMA of 65536 bytes

And the same day, from A Blurred Line's maps no playthrough reaches —its
Hover-Tram on map 32, the panoramas of 3, 6, 32 and 94, and the talks of
9 and 13—, the tramway, the shaft and the depot, maps 59 to 61:

    test_tramway.py     the conductor's ride: the screen shaking and the
                        hero turned by a route, unwaited, and the four
                        `ChangePBG`s that change how the sky scrolls; the
                        translucent ghost; and the couriers a parallel
                        `MoveEvent` walks and a parallel
                        `ChangeEventLocation` sends back
    test_panorama_ways.py
                        the shaft, all panorama, in mode 3, and the depot,
                        in mode 1: arriving, and scrolling on their own
    test_cable_car.py   the depot's cable car, baked into ChipSet 9 out of
                        `Picture/Gondola`: drawn
                        where the picture says, and above the hero

And the ridge, map 66, and the canopy, 67:

    test_veil_left_out.py
                        a picture over the whole screen half see-through
                        on a map with a panorama of its own: left out, the
                        slab and the sky seen without it, and the build
                        listing it as `veil-left-out`; and on the canopy,
                        whose panorama is never seen, the picture as its
                        veil, and nothing left out; and the canopy's path
                        to the ridge, the veil up, the ridge seen as it is

And the haze, map 68:

    test_veil_in_bg3.py
                        the same over a panorama that scrolls on its own
                        on both axes: the picture as its veil in BG3, the
                        sky in BG2 and the slab at 4 bits, in mode 1, with
                        the two scrolling apart, in a golden per core on
                        arriving and later; the message window over it
                        unblended; and the build listing it as a
                        `picture-as-veil` in BG3 and nothing left out

And the mist, map 84:

    test_mist.py        a veil enlarged past what BG3's tilemap holds: its
                        mist at 250 %, slid from (500, 141) to (0, 120)
                        in sixteen seconds and shown again, as The Way's
                        map 29; in BG3, sliding and jumping back, in a
                        golden per core on arriving and later, and the
                        build listing it as a `picture-as-veil` in BG3

And the fogwood, map 70:

    test_veil_over_mode1.py
                        a veil's map the project lists in `[graphics]
                        veil_over_mode1`: the picture as its veil in BG3,
                        the grass at 4 bits in BG1 and the trees in BG2,
                        over the hero, in mode 1, in a golden per core on
                        arriving and later; and the build listing it as a
                        `picture-as-veil` in BG3 over mode 1

And the flight, map 72:

    test_flight.py      more walkers by a type than the eight slots they
                        share: the three that flee, in sight, take the
                        slots of wanderers out of it and flee; walked east,
                        the wanderers in sight get them back

And the throng, map 73:

    test_throng.py      more on screen than the cache's slots: the
                        doorkeeper, a cell from the hero, is drawn and the
                        furthest onlookers wait; standing still, nobody
                        changes hands; and a golden

And the gate, map 110:

    test_gate.py        a banner as a band of BG2 in "+above", first in
                        the sprite bank where BG2 reaches it: the band up,
                        every guard drawn, and a golden

And the rehearsal, map 150:

    test_msu_tempos.py  with MSU-1, a song starts the track at the tempo it
                        is asked for at, another tempo does not start it over,
                        and it comes back from a battle, a memorized song,
                        the inn and a save at the tempo last asked for
    test_msu_balance_starts_over.py
                        with MSU-1, a song the project names starts over when
                        its balance changes, by a `PlayBGM` or by a map's own,
                        and not when only its volume or its tempo does

And the porch and the lobby, maps 900 and 901, with MSU-1 and without:

    test_effects_on_entry.py
                        an effect asked for on a map's first ticks stops the
                        picture while it goes up, and is heard right after;
                        on a map the project lists it was up before the map
                        was shown, and stops nothing

And the attic, map 563:

    test_fused_past_1024.py
                        its ground, past the 1,024 tiles a tilemap entry
                        names, is drawn with the ones most like each other
                        fused, and the build says how many

And the storehouse, map 930, which the cartridge carries once for each side of
a switch, `[[maps.by_switch]]`:

    test_map_by_a_switch.py
                        with the switch off and with it on a teleport to it
                        arrives on the one it says, each with its ChipSet and
                        its 162 chests, more than the console's RAM holds,
                        painted into the map and stopping the hero

And the arboretum, map 940:

    test_arboretum.py   still events side by side go in one object, two a
                        slot: every pixel of every piece of its six trees is
                        where its event stands, none waits for a slot, and one
                        drawn by the event beside it blocks all the same

And the concourse, map 920, with the fair, the mural, the costumes and the camp,
on `test-msu-poses` and on its twin:

    test_msu_poses.py   the poses read from the `.msu` into WRAM are the ones in
                        the twin's ROM, each a map's table points at, after a
                        teleport, a battle, a menu and a save loaded; and the
                        concourse, some of whose poses stay in the ROM, looks the
                        same tick by tick

A capture with no golden is left in `tests/snapshots/golden/` and the test
fails: it is looked at and, if it is right, copied to `tests/golden/` in a
commit of its own that says why.
