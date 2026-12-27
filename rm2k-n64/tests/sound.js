// What the console plays: sound.js <rom> <wav> <frames>.
ares.setRenderer("none"); ares.setHomebrew(true); ares.loadRom(ares.args[0]); ares.resume(); ares.waitFrames(200); ares.startAudio(); ares.waitFrames(+ares.args[2]); ares.stopAudio().save(ares.args[1]);
