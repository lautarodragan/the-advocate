ares.setRenderer("none"); ares.setHomebrew(true); ares.loadRom(ares.args[0]); ares.resume();
if (!ares.waitLog("TOUR OVER", 400)) throw new Error("the tour did not end");
