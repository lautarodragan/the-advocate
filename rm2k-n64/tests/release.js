// release.js <rom> <c_fires> <numbers> <dbg_ghost> <ghosting> <talking> <map>: START opens Settings on the title, on the map and over a message, and Z and C up and left do nothing. c_fires is what Settings' third line changes.
const [rom, ...at] = ares.args; const [FIRES, NUMBERS, GHOST, GHOSTING, TALKING, MAP] = at.map(Number); const get = (a, n = 1) => parseInt(ares.peek(a, n), 16);
ares.setRenderer("none"); ares.setHomebrew(true); ares.loadRom(rom); ares.resume(); const pad = ares.controller(1); let bad = 0, n = 0;
const shot = () => { ares.setRenderer("angrylion"); ares.waitFrames(6); ares.screenshot().save("r" + n++ + ".png"); ares.setRenderer("none"); };      // drawn only for the picture: it is most of the time
const tap = (b, w = 8) => { pad.hold(b); ares.waitFrames(3); pad.release(b); ares.waitFrames(w); };
const ok = (what, is) => { console.log((is ? "ok   " : "FAIL ") + what); if (!is) bad++; };
const settings = (look) => { const was = get(FIRES); tap("Start", 12); if (look) shot(); tap("Down"); tap("Down"); tap("Right"); const did = get(FIRES) != was; if (did) { tap("Left"); tap("B", 12); } return did; };
ares.waitFrames(150); shot(); ok("START on the title opens Settings", settings(true)); shot(); ok("and it is still the title", get(MAP, 4) == 0);
tap("A", 200); let over = false, plain = false;
for (let i = 0; i < 60 && !(over && plain); i++) {
  if (get(MAP, 4) == 0) { tap("A", 30); continue; }     // a name to give, or something before the first map
  const said = get(TALKING); if (said ? !over : !plain) { if (said) { ares.waitFrames(60); shot(); } if (settings(false)) { if (said) { over = true; shot(); } else plain = true; } }
  tap("A", 20);
}
ok("START on the map opens Settings", plain); console.log((over ? "ok   " : "--   ") + "START over a message opens Settings" + (over ? "" : ": none came up"));
tap("Z"); ok("Z shows nothing", !get(NUMBERS)); tap("C-Up"); ok("C up does nothing", !get(GHOST)); pad.hold("C-Left"); ares.waitFrames(6); ok("C left does nothing", !get(GHOSTING)); pad.release("C-Left");
console.log(bad ? "BAD" : "DONE"); ares.exit(bad ? 1 : 0);
