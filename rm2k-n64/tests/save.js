// save.js <rom> <gold> <map> <talking> <frames>: the money and the map saved have to be the ones that come back: the pictures alone say nothing.
ares.setRenderer("none"); ares.setHomebrew(true); ares.loadRom(ares.args[0]); ares.resume(); const pad = ares.controller(1); let n = 0;
const shot = () => { ares.setRenderer("angrylion"); ares.waitFrames(6); ares.screenshot().save("m" + String(n++).padStart(2, "0") + ".png"); ares.setRenderer("none"); };      // drawn only for the picture: it is most of the time
const tap = (b, w = 8) => { pad.hold(b); ares.waitFrames(3); pad.release(b); ares.waitFrames(w); };
const [GOLD, MAP, TALKING, FRAMES] = ares.args.slice(1).map(Number), get = (a, n = 4) => parseInt(ares.peek(a, n), 16), where = () => { const m = get(MAP); return m ? get(m + 4, 2) : 0; };
// The debug menu: START does not open it over a message, and the game stands still while it is open.
const debug = () => { for (let i = 0; i < 150; i++) { if (get(TALKING, 1)) { tap("A", 12); continue; } tap("Start", 12); const was = get(FRAMES); ares.waitFrames(12); if (get(FRAMES) == was && !get(TALKING, 1) && where()) return; tap("A", 12); } console.log("NO MENU"); ares.exit(1); };
ares.waitFrames(150); tap("A", 200); tap("C-Right", 40); tap("C-Left", 40); shot(); debug(); for (let i = 0; i < 3; i++) tap("Down"); tap("A", 12); for (let i = 0; i < 4; i++) tap("Down"); tap("A", 90); shot();      // 0 the map, 1 another
debug(); ares.poke(GOLD, "000010e1"); const at = where(); shot(); tap("Up"); shot(); for (let i = 0; i < 3; i++) tap("Down"); shot();   // 2 menu, 3 its end, 4 on Save
tap("A", 12); shot(); tap("A", 30); shot(); tap("Up"); tap("Up"); tap("A", 12); shot();            // 5 slots, 6 saved, 7 the game's menu
tap("Up"); tap("A", 12); tap("A", 120); shot(); ares.poke(GOLD, "00000000"); tap("A", 12); shot(); tap("A", 0);   // 8 title, 9 slots to load
for (let i = 0; i < 300 && (get(GOLD) != 4321 || !where()); i++) ares.waitFrames(1); console.log(get(GOLD) == 4321 && where() == at ? "LOADED" : "NOT LOADED: gold " + get(GOLD) + ", map " + where() + " and not " + at);
ares.waitFrames(120); shot(); tap("Start", 12); tap("B", 12); shot();                              // 10 back
ares.exit(0);
