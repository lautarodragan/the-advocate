ares.setRenderer("angrylion"); ares.setHomebrew(true); ares.loadRom(ares.args[0]); ares.resume(); const pad = ares.controller(1); let n = 0;
const shot = () => { ares.waitFrames(6); ares.screenshot().save("m" + String(n++).padStart(2, "0") + ".png"); };
const tap = (b, w = 8) => { pad.hold(b); ares.waitFrames(3); pad.release(b); ares.waitFrames(w); };
ares.waitFrames(150); tap("A", 200); tap("C-Right", 40); tap("C-Left", 40); shot(); tap("Start", 12); for (let i = 0; i < 2; i++) tap("Down"); tap("A", 12); for (let i = 0; i < 4; i++) tap("Down"); tap("A", 90); shot();      // 0 the map
tap("Start", 12); shot(); tap("Up"); shot(); tap("Down"); tap("Down"); shot();                    // 1 menu, 2 its end, 3 on Save
tap("A", 12); shot(); tap("A", 30); shot(); tap("Up"); tap("A", 12); shot();                       // 4 slots, 5 saved, 6 the game's menu
tap("Up"); tap("A", 12); tap("A", 120); shot(); tap("A", 12); shot(); tap("A", 150); shot();       // 7 title, 8 slots to load, 9 back
tap("Start", 12); tap("B", 12); shot();
