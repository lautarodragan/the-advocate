ares.setRenderer("none"); ares.setHomebrew(true); ares.loadRom(ares.args[0]); ares.resume(); if (!ares.waitLog("ALL TRIED", 300)) throw new Error("not all tried");
