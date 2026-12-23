//! The text boxes: the block of the ROM where they live, and the shape of
//! each one.
//!
//! `OP_MESSAGE` carries an offset within the block and not a text, so the
//! whole cartridge shares one numbering, and a box the game repeats —whole
//! boxes are repeated often— is stored once: the content is the key.

use crate::fail::{Bad, Result, Step, Stop};
use rm2k_snes_text::exfont;
use rm2k_snes_text::font::{CONSOLE_GLYPHS, LATIN_FIRST, LATIN_GLYPHS, WIDTH};
use rm2k_snes_text::plain::plain_text_but;
use rm2k_snes_text::refit::{
    control_of, is_backslash_mark, is_control, with_wait_escapes, Control, Measure, Untailed,
    ESCAPE,
};
use std::collections::{BTreeMap, HashMap};

/// The first byte value that stands for a pair of letters and not for one,
/// in a cartridge whose boxes draw no Latin-1 letter.
///
/// A letter goes as its index in the font, ASCII minus 32, and the font has
/// the 95 printable ASCII characters and, after them, the cursor's blank
/// —`CURSOR_BLANK` in `rm2k-snes-text`, DEL—: 0 to 95. Then come the
/// Latin-1 letters the cartridge's boxes draw, if any —see
/// [`Window::carrying`]—, and the pairs start after them: see
/// [`Window::pair_first`]. Every value from there up is one the text never
/// uses as a letter, so each can mean two letters: that is DTE, dual tile
/// encoding, of a single level —a pair is two letters, never a letter and
/// another pair—. The ROM's composer looks a value from there up in the pair
/// table and draws the two letters one after the other, as if they had come
/// in two bytes. It was 95 until the cursor's blank, on 2026-10-03.
pub const PAIR_FIRST: u8 = 96;

/// How many letters past the console's 96 a cartridge's boxes can draw
/// —Latin-1's and the ExFont icons' halves—. Past this, the least used are
/// shown plain, or dropped if they are an icon's.
///
/// Until 2026-11-02 it was 32: the console's letters had to stay below 128,
/// because the composer kept the second letter of a pair waiting with bit 7
/// set —`FAR_MSG_SECOND`, in runtime/message_letter.s—, and Zounds' boxes
/// draw 18 Latin-1 letters and the halves of a dozen icons. It waits plus
/// one now, and the cap is the pairs': each letter carried takes the value
/// of one, and 64 leave [`PAIRS_MAX`] less 64 for the text.
pub const LETTERS_MAX: usize = 64;

/// The byte that stands for **a variable's value**, `\V[n]`: the next two
/// bytes are the variable's slot, low first, and the ROM's composer writes its digits there
/// when it opens the box —see `msg_letter` in runtime/message_letter.s—.
///
/// It is the last of the pair range, taken from the pairs, and not a value
/// below `PAIR_FIRST`: those are the font's 96 letters, all of them used. The
/// pair it displaces is the least frequent of the table.
pub const VARIABLE: u8 = 0xFF;

/// The byte that stands for **an escape the ROM does where it is** —a wait
/// in the middle of the box, `\.`, `\|` or `\!`; the colour `\c[n]`; the
/// speed `\s[n]`; the instant text `\>` and `\<`—: the next byte says which
/// —see [`WAIT_KEY`], [`COLOUR_FIRST`], [`SPEED_FIRST`] and
/// [`INSTANT_ON`]—, and the ROM's composer, which types the box, does it
/// there —see runtime/message_pace.s—. It is the one before [`VARIABLE`],
/// taken from the pairs like it.
///
/// It counts in the line's length like a letter, and the composer takes it
/// off when it reads it: that way one at the end of a line —after its last
/// letter, where nothing would read it— is still inside the line.
pub const CONTROL: u8 = 0xFE;

/// The byte that stands for **an actor's name**, `\N[n]` written when the
/// box opens: the next byte is the actor, by its LDB number, and 0 is the
/// party's leader. The ROM's composer hands out the name's letters there
/// —see `msg_name_mark` in runtime/actor_names.s—, from the same text the
/// battle draws it with, so a `ChangeHeroName` shows. It is the one before
/// [`WAIT`], taken from the pairs like it.
///
/// Only the names that are not known when building go this way: `\N[0]`
/// and an actor some `ChangeHeroName` renames. Every other `\N[n]` is the
/// database's name, written into the text by the compiler —see `with_names`
/// in `compile.rs`—.
pub const NAME: u8 = 0xFD;

/// What follows [`CONTROL`] for a wait: the frames, or a key. `\.` is 16
/// frames and not the quarter of a second the help says, and `\|` 61 and not
/// 60: easyrpg's `Window_Message`, measured on RPG_RT. A speed past 16
/// lengthens `\.`, and the ROM adds it, since the speed is known when the
/// box is typed.
pub const WAIT_KEY: u8 = 0;
pub const WAIT_QUARTER: u8 = 16;
pub const WAIT_SECOND: u8 = 61;

/// What follows [`CONTROL`] for the colour: this plus the System's text
/// colour, 0 to 19.
pub const COLOUR_FIRST: u8 = 0x80;

/// What follows [`CONTROL`] for the speed: this plus the speed, 1 to 20.
pub const SPEED_FIRST: u8 = 0xA0;

/// What follows [`CONTROL`] for the instant text: `\>` and `\<`.
pub const INSTANT_ON: u8 = 0xC0;
pub const INSTANT_OFF: u8 = 0xC1;

/// How many pairs fit without Latin-1 letters: the values from `PAIR_FIRST`
/// up to the one before [`NAME`]. Each letter a cartridge draws takes one.
pub const PAIRS_MAX: usize = NAME as usize - PAIR_FIRST as usize;

/// How a `\V[n]` travels inside a line between the compiler and this
/// module: one character of Unicode's last private use plane, this plus the
/// slot. Plane 16 and not plane 15 with the other marks since 2026-12-07,
/// when the slot stopped being a byte: plane 15 has the waits' marks a
/// byte's worth past `0xF0000`. No text of a game can carry it —[`units`] stops at anything outside
/// printable ASCII— so it cannot be mistaken for a letter, and as a single
/// character it goes through the escape tail, the trimming and the
/// deduplication key like any other.
const VARIABLE_MARK: u32 = 0x10_0000;
/// How many slots [`VARIABLE_MARK`] holds: every slot a variable can take.
const VARIABLE_MARKS: u32 = crate::compile::VAR_SLOT_MAX as u32 + 1;

/// The mark of a variable's value, with its slot: see [`VARIABLE_MARK`].
pub fn variable_mark(slot: u16) -> char {
    char::from_u32(VARIABLE_MARK + slot as u32).unwrap()
}

/// How a name written at run time travels in a line, like
/// [`VARIABLE_MARK`]: this plus the actor, 0 the leader. Past the waits'
/// marks, which `rm2k-snes-text` keeps from `0xF0100`.
const NAME_MARK: u32 = 0xF0200;

/// The mark of the name of `actor`, 0 the leader: see [`NAME`].
pub fn name_mark(actor: u8) -> char {
    char::from_u32(NAME_MARK + actor as u32).unwrap()
}

/// How many letters past the console's 96 a window can draw: Latin-1's 96
/// and the halves of the ExFont's 52 icons —see `rm2k_snes_text::exfont`—,
/// in that order in [`Window::latin`].
pub const LETTER_SLOTS: usize = LATIN_GLYPHS + exfont::HALVES;

/// Where `c` is in [`Window::latin`], if it is a Latin-1 letter or a half
/// of an icon.
pub fn latin_slot(c: char) -> Option<usize> {
    if let Some((icon, side)) = exfont::half_of(c) {
        return Some(LATIN_GLYPHS + 2 * icon + side);
    }
    (c as u32)
        .checked_sub(LATIN_FIRST)
        .map(|i| i as usize)
        .filter(|&i| i < LATIN_GLYPHS)
}

/// The letter at `i` of [`Window::latin`].
fn latin_char(i: usize) -> Option<char> {
    if i >= LATIN_GLYPHS {
        let half = i - LATIN_GLYPHS;
        return (half < exfont::HALVES).then(|| exfont::halves(half / 2)[half % 2]);
    }
    char::from_u32(LATIN_FIRST + i as u32)
}

/// One unit of a line: a letter, as its index in the font, or a variable's
/// value, as its slot.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Letter(u8),
    Variable(u16),
    /// A name, as the actor: see [`NAME`].
    Name(u8),
    /// A wait, a colour, a speed or the instant text, as what follows
    /// [`CONTROL`].
    Control(u8),
}

/// What follows [`CONTROL`] for `control`.
fn control_byte(control: Control) -> u8 {
    match control {
        Control::Wait('.') => WAIT_QUARTER,
        Control::Wait('|') => WAIT_SECOND,
        Control::Wait(_) => WAIT_KEY,
        Control::Colour(n) => COLOUR_FIRST + n,
        Control::Speed(n) => SPEED_FIRST + n,
        Control::Instant(true) => INSTANT_ON,
        Control::Instant(false) => INSTANT_OFF,
    }
}

/// The pair table of a text block: which two letters each value from
/// `first` up stands for —[`PAIR_FIRST`], or past the Latin-1 letters the
/// boxes draw—.
///
/// **A pair never leaves a line**, and that is what keeps it from splitting
/// anything: a line is only letters —the escapes travel in the box's header,
/// see `HEADER_LINES`, and the length goes in its own byte before the line—,
/// so two neighbouring letters of a line are always two letters. And the
/// length byte keeps counting letters, not bytes: the composer goes letter
/// by letter, at the same pace as without pairs, and a box draws exactly the
/// same.
#[derive(Debug, Clone, PartialEq)]
pub struct Pairs {
    table: Vec<(u8, u8)>,
    code: HashMap<(u8, u8), u8>,
    first: u8,
}

impl Default for Pairs {
    fn default() -> Pairs {
        Pairs::from_table_at(Vec::new(), PAIR_FIRST)
    }
}

impl Pairs {
    /// The `PAIRS_MAX` most frequent pairs of neighbouring letters across
    /// `lines`, each line as font indices.
    ///
    /// By plain frequency, ties broken by the pair itself so that the table
    /// does not depend on the order of a `HashMap`. Re-counting after each
    /// choice —the one-level variant of byte pair encoding— was measured
    /// too, on `release`'s block, and came out 144 bytes bigger out of
    /// 94 KB: not worth the loop.
    pub fn choose<'a>(lines: impl IntoIterator<Item = &'a [u8]>, first: u8) -> Pairs {
        let mut count: HashMap<(u8, u8), usize> = HashMap::new();
        for line in lines {
            for w in line.windows(2) {
                *count.entry((w[0], w[1])).or_default() += 1;
            }
        }
        let mut ranked: Vec<((u8, u8), usize)> = count.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let max = NAME as usize - first as usize;
        Pairs::from_table_at(
            ranked.into_iter().take(max).map(|(p, _)| p).collect(),
            first,
        )
    }

    pub fn from_table(table: Vec<(u8, u8)>) -> Pairs {
        Pairs::from_table_at(table, PAIR_FIRST)
    }

    /// A table whose first pair is `first`.
    pub fn from_table_at(table: Vec<(u8, u8)>, first: u8) -> Pairs {
        assert!(first >= PAIR_FIRST && table.len() <= NAME as usize - first as usize);
        let code = table
            .iter()
            .enumerate()
            .map(|(i, &p)| (p, first + i as u8))
            .collect();
        Pairs { table, code, first }
    }

    /// The value of its first pair.
    pub fn first(&self) -> u8 {
        self.first
    }

    /// One line of letters in as few bytes as the table allows.
    ///
    /// Greedy from the left, and it is not a shortcut: each pair taken saves
    /// one byte, so the fewest bytes is the most pairs that do not overlap,
    /// and along a line that is choosing intervals of two —taking the one
    /// that ends first, which is the one that starts here, is optimal—.
    pub fn encode(&self, letters: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(letters.len());
        let mut i = 0;
        while i < letters.len() {
            match letters
                .get(i + 1)
                .and_then(|&b| self.code.get(&(letters[i], b)))
            {
                Some(&code) => {
                    out.push(code);
                    i += 2;
                }
                None => {
                    out.push(letters[i]);
                    i += 1;
                }
            }
        }
        out
    }

    /// The table as the ROM reads it: two bytes per value from `first`
    /// up, the first letter and then the second, so that one 16-bit read
    /// brings both. Never empty: the assembler needs the label resolved even
    /// if the ROM never reads it.
    pub fn bytes(&self) -> Vec<u8> {
        if self.table.is_empty() {
            return vec![0];
        }
        self.table.iter().flat_map(|&(a, b)| [a, b]).collect()
    }

    pub fn len(&self) -> usize {
        self.table.len()
    }

    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }
}

/// How many pauses fit in the box's header: four bits. The most the game
/// uses is three in a row (`\|\|\|\^`, twice, on map 108); more than fifteen
/// does not fit in the high nibble and the page does not compile instead of
/// lasting too little. `rm2k-snes-text`'s number, with its escape tail.
pub use rm2k_snes_text::refit::PAUSES_MAX;

/// The header byte of a box: bits 0-2 are how many lines, bit 3 is "it
/// closes on its own" and bits 4-7 how many pauses.
///
/// The escapes go here and not in one more operand of `OP_MESSAGE` because
/// here they come for free: a window's lines are four at most, so the byte
/// that counts them had five unused bits. One more operand would cost one
/// byte for each of the game's 2895 boxes and it would have to be emitted
/// anyway in the 2855 that carry no tail.
///
/// ```text
/// bits 0-2   how many lines it carries, from 0 to 4
/// bit  3     it closes on its own: the `\^`
/// bits 4-7   how many pauses, from 0 to 15: the `\|`s
/// ```
///
/// The order is not arbitrary: the lines go at the bottom because it is what
/// the ROM reads in the compositor's loop —`and #HEADER_LINES` and done— and
/// the pauses at the top because they are read only once, on opening, where
/// an extra `lsr` does not show.
pub const HEADER_LINES: u8 = 0x07;
pub const HEADER_AUTO_CLOSE: u8 = 0x08;

/// Where the text of a box with a face starts, in pixels from the left of
/// the text area, whichever side the face is on: RM2k's `LeftMargin +
/// FaceSize + RightFaceMargin`, 8 + 48 + 16 —`Window_Message`, easyrpg—,
/// and the pixels a line loses to it. The runtime has the same number as
/// `FACE_TEXT_X`, from the screens' layout; with a face on the right the
/// text starts at the left and stops where the face starts, which leaves
/// the line the same width.
pub const FACE_TEXT_X: usize = 72;

/// The size of the console's message window, which the request brings: the
/// runtime draws it, and the converter is where its size is written.
///
/// A line is measured **in pixels**, with the advance of each glyph of the
/// font the console draws it with: `advances`, from the space on, the
/// cursor's blank last. Until 2026-10-03 it was `columns` letters, every one
/// six pixels wide; [`Window::columns`] is still that.
///
/// The Latin-1 letters the font draws come in `latin`, and only the ones
/// in `carried` are drawn: a window carries none until
/// [`Window::carrying`] says which, so a box shows the rest as their plain
/// stand-ins —see `rm2k_snes_text::plain`—. The troops' window never
/// carries any: the battle draws their boxes with the text screens' glyphs,
/// which are ASCII.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub width: usize,
    pub lines: usize,
    pub advances: [u8; CONSOLE_GLYPHS],
    /// Each Latin-1 letter's advance, U+00A0 first, and after them each
    /// half of an icon's —see [`LETTER_SLOTS`]—; 0 for one the font does
    /// not draw.
    pub latin: [u8; LETTER_SLOTS],
    /// The index of each of those in the console's font; 0 for one this
    /// window shows plain, or drops if it is an icon's half.
    pub carried: [u8; LETTER_SLOTS],
    /// The text tiles the windows of `ShowWindow` leave for their
    /// background, the last of the bank's: one, or sixteen —a 32x32
    /// pattern— when a System of the cartridge tiles one under its windows.
    /// See [`crate::windows::Registry`].
    pub background_tiles: usize,
}

impl Window {
    /// This window with a face in it: its lines are [`FACE_TEXT_X`] shorter.
    pub fn beside_a_face(self) -> Window {
        Window {
            width: self.width.saturating_sub(FACE_TEXT_X),
            ..self
        }
    }

    /// A window of `columns` letters of RM2k's fixed six-pixel font.
    pub const fn columns(columns: usize, lines: usize) -> Window {
        Window {
            width: columns * WIDTH,
            lines,
            advances: [WIDTH as u8; CONSOLE_GLYPHS],
            latin: [0; LETTER_SLOTS],
            carried: [0; LETTER_SLOTS],
            background_tiles: 1,
        }
    }

    /// This window drawing `letters`, in that order, after the console's
    /// 96 glyphs; any other is shown plain. A letter the font does not draw
    /// is left out, and so is any past [`LETTERS_MAX`].
    ///
    /// **An icon's two halves go together**, the left one first: either
    /// of them carries both, and when only one place is left, neither goes,
    /// so no box draws half an icon.
    pub fn carrying(mut self, letters: &[char]) -> Window {
        self.carried = [0; LETTER_SLOTS];
        let mut next = CONSOLE_GLYPHS;
        for &c in letters {
            let wanted: Vec<char> = match exfont::half_of(c) {
                Some((icon, _)) => exfont::halves(icon).to_vec(),
                None => vec![c],
            };
            let slots: Option<Vec<usize>> = wanted.iter().map(|&w| latin_slot(w)).collect();
            let Some(slots) = slots else {
                continue;
            };
            if slots
                .iter()
                .all(|&i| self.latin[i] > 0 && self.carried[i] == 0)
                && next + slots.len() <= CONSOLE_GLYPHS + LETTERS_MAX
            {
                for i in slots {
                    self.carried[i] = next as u8;
                    next += 1;
                }
            }
        }
        self
    }

    /// This window drawing every letter the font draws: what the pass that
    /// only gathers the texts compiles with, so that which of them the
    /// boxes use can be counted —see `Messages::letters_used`—. Their
    /// indices go past [`LETTERS_MAX`], and its bytes are never emitted.
    /// With the icons' halves they go past a byte too: those past 255 all
    /// take 255, which still says "carried" —0 is "shown plain"—, and
    /// nothing reads them as a glyph.
    pub fn carrying_all(self) -> Window {
        let all: Vec<char> = (0..LETTER_SLOTS).filter_map(latin_char).collect();
        let mut w = self.carrying(&[]);
        let mut next = CONSOLE_GLYPHS;
        for c in all {
            let i = latin_slot(c).unwrap();
            if w.latin[i] > 0 {
                w.carried[i] = next.min(255) as u8;
                next += 1;
            }
        }
        w
    }

    /// The letters it draws, in the order of their indices: Latin-1's and
    /// the icons' halves.
    pub fn letters(&self) -> Vec<char> {
        let mut out: Vec<(u8, char)> = (0..LETTER_SLOTS)
            .filter(|&i| self.carried[i] > 0)
            .map(|i| (self.carried[i], latin_char(i).unwrap()))
            .collect();
        out.sort();
        out.into_iter().map(|(_, c)| c).collect()
    }

    /// The index of `c` in the console's font, if this window draws it.
    fn carried_index(&self, c: char) -> Option<u8> {
        latin_slot(c).map(|i| self.carried[i]).filter(|&k| k > 0)
    }

    /// The first byte value that is a pair in this window's boxes: past
    /// the console's 96 glyphs and the Latin-1 letters it draws.
    pub fn pair_first(&self) -> u8 {
        PAIR_FIRST + self.carried.iter().filter(|&&k| k > 0).count() as u8
    }

    /// What `c` moves the line. A variable's value counts as **one digit**,
    /// and a name written at run time as one too: how many letters each takes
    /// is known only when the box opens, and the ROM cuts at the edge what
    /// grows past it, which is what RM2k does with a line a name makes too
    /// long —it does not wrap it again—. A character the font does not have
    /// is a space: [`Messages::add`] has stood in the plain ASCII for the
    /// ones that have it, and [`units`] stops the page on the rest.
    pub fn advance(&self, c: char) -> usize {
        if is_control(c) {
            return 0; // a wait, a colour, a speed: they draw nothing
        }
        if self.carried_index(c).is_some() {
            return self.latin[latin_slot(c).unwrap()] as usize;
        }
        let c = if is_backslash_mark(c) { ESCAPE } else { c };
        let code = c as u32;
        if (VARIABLE_MARK..VARIABLE_MARK + VARIABLE_MARKS).contains(&code)
            || (NAME_MARK..NAME_MARK + 0x100).contains(&code)
        {
            return self.advances[('0' as usize) - 32] as usize;
        }
        match code.checked_sub(32) {
            Some(i) if (i as usize) < CONSOLE_GLYPHS => self.advances[i as usize] as usize,
            _ => self.advances[0] as usize,
        }
    }

    /// How the reflow measures a line of this window: the Latin-1 letters
    /// it draws with their own advance, the rest as their stand-ins.
    pub fn measure(&self) -> Measure {
        let mut advances = self.advances.to_vec();
        advances.resize((LATIN_FIRST - 32) as usize, 0);
        advances.extend((0..LATIN_GLYPHS).map(|i| {
            if self.carried[i] > 0 {
                self.latin[i]
            } else {
                0
            }
        }));
        // The measure has one advance for every half: the widest of the
        // carried ones, which is all of them, six pixels —an icon that is
        // dropped is measured as if it were drawn, and that only cuts a line
        // sooner—.
        let half = (LATIN_GLYPHS..LETTER_SLOTS)
            .filter(|&i| self.carried[i] > 0)
            .map(|i| self.latin[i])
            .max()
            .unwrap_or(0);
        Measure::from_advances(advances, self.width).with_icons(half)
    }

    /// The longest start of `text` that fits in a line.
    pub fn fit(&self, text: &str) -> String {
        let mut used = 0;
        text.chars()
            .take_while(|&c| {
                used += self.advance(c);
                used <= self.width
            })
            .collect()
    }
}

/// The lines without their escape tail, how many pauses it has and whether
/// it closes on its own.
///
/// The two escapes are accepted only as a tail at the end of the box's last
/// line, spaces in between included —a space at the end of a line draws
/// nothing—. `\.`, `\!` and `\|` in the middle are waits, and come out as
/// marks in the lines —see [`CONTROL`]—; any other escape is dropped, as
/// below.
///
/// Across ABL's 328 maps both escapes appear **always as a tail at the end
/// of the box's last line** —measured: 40 boxes, and not one with an escape
/// in the middle nor on a line other than the last—. Other games do put
/// them in the middle, and since 2026-10-12 the ROM stops there: until then
/// the window was drawn all at once and they were dropped.
///
/// The tail may carry spaces in between —it happens only once, in map 98's
/// `RunDirectorScene`, which writes `\| \| \| \^`— and it eats them: a space
/// at the end of a line does not draw a single pixel, so removing it does
/// not change the screen.
///
/// The escape codes the game's text uses: `\|` is a pause and `\^` closes
/// the box without waiting for the player to press anything. Both are time
/// and not text, and since 2026-09-13 both are done: they travel in the
/// box's header —see `HEADER_LINES`— and the ROM's interpreter reads them
/// from there.
///
/// They are done for real and not by quietly deleting them, which was the
/// cheap temptation: with `\^` the box closes on its own, so the ROM would
/// be left waiting for an A that RM2k never asked for and the whole page
/// would last as long as the player takes.
///
/// The colour, the speed and the instant text are marks too, which the ROM
/// types —see [`CONTROL`]—. **Any other escape is dropped**, and the box
/// compiles without it: the gold window, the half space. Drawing one as its
/// letters would show, and leaving the page out —what was done until
/// 2026-10-15— kept games from being played for a color. What is dropped
/// comes back in `Untailed::dropped`, and [`Messages`] keeps it until the
/// compiler takes it —[`Messages::take_dropped`]— to note it as a loss, so
/// the build lists it in `degradations.json`. `\V[n]` and `\N[n]` do not
/// come through here: the compiler turns them into marks before —see
/// [`VARIABLE`]— and the ROM writes the digits or the name when the box
/// opens.
///
/// **The rule is `rm2k-snes-text`'s**, `refit::escape_tail`, with its
/// cases: the boxes are reflowed around it for the console's window before
/// the compiler sees them, and the compiler cuts the tail off with the same
/// one. What it cannot compile stops the page.
pub fn escape_tail(lines: &[String]) -> Step<Untailed> {
    rm2k_snes_text::refit::escape_tail(lines).map_err(|_| Stop::Cannot)
}

/// What a dropped escape loses, said for `degradations.json`: the escape as
/// written, and what RPG_RT does with it.
pub fn dropped_escape(escape: &str) -> String {
    let what = match escape.chars().nth(1) {
        Some('c' | 'C') => "the text's color",
        Some('s' | 'S') => "the text's speed",
        Some('n' | 'N') => "an actor's name the compiler could not write",
        Some('v' | 'V') => "a variable's value the compiler could not write",
        Some('$') => "the gold window",
        Some('>') => "the instant text",
        Some('<') => "the end of the instant text",
        Some('_') => "a half space",
        _ => {
            return format!(
                "{escape} is dropped from a text box, as RPG_RT shows nothing for it either"
            )
        }
    };
    format!("{escape} is dropped from a text box, and with it {what}")
}

/// The units of what fits of a line: each letter as its font index, that is
/// ASCII minus 32 —the cursor's blank, DEL, is 95—, and each variable mark
/// as its slot; a letter the font does not have is an error. `Messages::add`
/// stands the plain ASCII in for the ones that have it —see
/// `rm2k_snes_text::plain`— and asks after, and stops the page that shows
/// one without it.
fn units(text: &str, window: Window) -> Result<Vec<Unit>> {
    window
        .fit(text)
        .chars()
        .map(|ch| {
            let ch = if is_backslash_mark(ch) { ESCAPE } else { ch };
            let c = ch as u32;
            if let Some(control) = control_of(ch) {
                return Ok(Unit::Control(control_byte(control)));
            }
            if (VARIABLE_MARK..VARIABLE_MARK + VARIABLE_MARKS).contains(&c) {
                return Ok(Unit::Variable((c - VARIABLE_MARK) as u16));
            }
            if (NAME_MARK..NAME_MARK + 0x100).contains(&c) {
                return Ok(Unit::Name((c - NAME_MARK) as u8));
            }
            if let Some(k) = window.carried_index(ch) {
                return Ok(Unit::Letter(k));
            }
            if !(32..32 + CONSOLE_GLYPHS as u32).contains(&c) {
                return Err(Bad::new(format!(
                    "the message has a character that is not in the font: {ch:?}"
                )));
            }
            Ok(Unit::Letter((c - 32) as u8))
        })
        .collect()
}

/// The runs of letters of a line, cut at each variable, name and wait: a
/// pair never takes a letter from each side of one, because between them
/// the ROM writes digits or a name, or stops.
fn letter_runs(units: &[Unit]) -> Vec<Vec<u8>> {
    let mut runs = vec![vec![]];
    for u in units {
        match *u {
            Unit::Letter(l) => runs.last_mut().unwrap().push(l),
            Unit::Variable(_) | Unit::Name(_) | Unit::Control(_) => runs.push(vec![]),
        }
    }
    runs.retain(|r| !r.is_empty());
    runs
}

/// A box as the ROM reads it: the header, and each line with its length
/// **in letters** and then its letters through the pair table —see
/// `Pairs`—. With an empty table each letter is its byte, as it was before
/// there were pairs.
///
/// A variable's value is [`VARIABLE`] and its slot, a word, and counts as **one**
/// letter in the length: how many digits it takes is known only when the
/// box opens, and the ROM adds the rest to the line's length there. A line
/// that grows past the window is cut by the composer at the edge.
///
/// A name written at run time is [`NAME`] and the actor, and counts as one
/// letter like a variable: the ROM adds the rest of the name's letters to the
/// line's length, or takes the one off if the name is empty.
///
/// A wait, a colour, a speed or the instant text is [`CONTROL`] and which
/// one, and counts as one letter too, which the ROM takes off when it reads
/// it.
pub fn message_bytes(
    lines: &[String],
    pauses: usize,
    auto_close: bool,
    window: Window,
    pairs: &Pairs,
) -> Result<Vec<u8>> {
    assert!(pauses <= PAUSES_MAX);
    let mut out = vec![
        lines.len().min(window.lines) as u8
            | if auto_close { HEADER_AUTO_CLOSE } else { 0 }
            | (pauses << 4) as u8,
    ];
    let boxed = lines
        .iter()
        .take(window.lines)
        .map(|t| units(t, window))
        .collect::<Result<Vec<_>>>()?;
    for text in boxed {
        out.push(text.len() as u8);
        let mut run = Vec::new();
        for u in text {
            match u {
                Unit::Letter(l) => run.push(l),
                Unit::Variable(slot) => {
                    out.extend(pairs.encode(&run));
                    run.clear();
                    out.push(VARIABLE);
                    out.extend(slot.to_le_bytes());
                }
                Unit::Name(actor) => {
                    out.extend(pairs.encode(&run));
                    run.clear();
                    out.extend([NAME, actor]);
                }
                Unit::Control(which) => {
                    out.extend(pairs.encode(&run));
                    run.clear();
                    out.extend([CONTROL, which]);
                }
            }
        }
        out.extend(pairs.encode(&run));
    }
    Ok(out)
}

type Key = (Vec<String>, usize, bool);

/// The ROM's text block, and the offset of each box.
///
/// It belongs to the whole ROM and not to the map: `OP_MESSAGE` carries an
/// offset within this block, so all maps share the numbering and the
/// converter emits it only once. What is repeated is stored only once —the
/// game repeats whole boxes, 418 of 2895— and it comes for free because the
/// content already is the key.
#[derive(Debug, Clone)]
pub struct Messages {
    /// How many bytes at a time the offset in the bytecode counts: each box
    /// starts at a multiple of it. Inside, everything is in bytes: the step
    /// is applied going in and going out.
    ///
    /// The game's block goes by eight —`MESSAGES_STEP` in `engine.rs` of
    /// rm2k-snes-mapdata, which has the why—, so the block can be 512 KB with
    /// a 16-bit operand; the others, like the troops', by one.
    pub step: usize,
    pub window: Window,
    pub data: Vec<u8>,
    /// The pairs its letters are written with; empty, one byte per letter.
    pub pairs: Pairs,
    /// Whether a block past what the operand reaches stops the compilation.
    /// Only `measuring` turns it off: see there.
    capped: bool,
    /// Whether its `ShowMessage`s are drawn by the battle, which puts a box
    /// up whole: their waits, colours and speeds are dropped, as a choice's.
    /// See [`Messages::of_a_battle`].
    untyped: bool,
    where_: HashMap<Key, usize>,
    texts: BTreeMap<usize, Vec<String>>,
    /// What the boxes added dropped, until the compiler takes it: see
    /// [`Messages::take_dropped`].
    dropped: Vec<String>,
    /// The letters the boxes added showed plain, until the compiler takes
    /// them: see [`Messages::take_plain`].
    plain: Vec<char>,
}

impl Messages {
    pub fn new(step: usize, window: Window) -> Messages {
        Messages {
            step,
            window,
            data: Vec::new(),
            pairs: Pairs::default(),
            capped: true,
            untyped: false,
            where_: HashMap::new(),
            texts: BTreeMap::new(),
            dropped: Vec::new(),
            plain: Vec::new(),
        }
    }

    /// One that writes its letters with `pairs`.
    pub fn with_pairs(step: usize, window: Window, pairs: Pairs) -> Messages {
        Messages {
            pairs,
            ..Messages::new(step, window)
        }
    }

    /// One that only gathers the texts so that the pairs can be chosen over
    /// them —see `choose_pairs`—, without the cap of the operand: without
    /// pairs the block can pass the reach that it will not pass with them,
    /// and stopping there would stop the cartridge for a block that is never
    /// emitted.
    pub fn measuring(step: usize, window: Window) -> Messages {
        Messages {
            capped: false,
            ..Messages::new(step, window)
        }
    }

    /// This one as the troops' block: what [`Messages::add_waiting`] is asked
    /// to keep is dropped, as [`Messages::add`] does. Until 2026-12-18 the
    /// marks went in the block, and the battle, which does not know them,
    /// drew each as two letters and lost count of the line's: the boxes of
    /// Zounds' stealing, whose items are in colours.
    pub fn of_a_battle(self) -> Messages {
        Messages {
            untyped: true,
            ..self
        }
    }

    /// The pair table for the boxes it holds: the ones left after every
    /// `rewind`, which are the ones that go into the cartridge.
    pub fn choose_pairs(&self) -> Result<Pairs> {
        self.choose_pairs_for(self.window)
    }

    /// [`Messages::choose_pairs`], for the boxes as `window` will write
    /// them: the gathering pass draws every Latin-1 letter, and the
    /// cartridge only the ones `window` carries —the rest go plain—.
    pub fn choose_pairs_for(&self, window: Window) -> Result<Pairs> {
        let mut runs = Vec::new();
        for t in self.texts.values().flatten() {
            let (t, _) = plain_text_but(t, |c| window.carried_index(c).is_some());
            runs.extend(letter_runs(&units(&t, window)?));
        }
        Ok(Pairs::choose(
            runs.iter().map(|l| l.as_slice()),
            window.pair_first(),
        ))
    }

    /// The Latin-1 letters its boxes draw —the ones left after every
    /// `rewind`—, the most used first, ties by the letter: what
    /// [`Window::carrying`] is given after the gathering pass.
    pub fn letters_used(&self) -> Vec<char> {
        let mut count: BTreeMap<char, usize> = BTreeMap::new();
        for t in self.texts.values().flatten() {
            for c in t
                .chars()
                .filter(|&c| self.window.carried_index(c).is_some())
            {
                *count.entry(c).or_default() += 1;
            }
        }
        let mut ranked: Vec<(char, usize)> = count.into_iter().collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        ranked.into_iter().map(|(c, _)| c).collect()
    }

    /// The offset of this box, storing it the first time.
    ///
    /// The escape tail comes off **here** —see `escape_tail`— and not in the
    /// compiler, so that everyone who builds a box goes through the same
    /// place: the game's `ShowMessage`s and those of the test pages —which
    /// is how this is tested: the test game's `auto-close`, in
    /// `test_box_waits.py`— and a
    /// `ShowChoice`'s options.
    ///
    /// Trimming to what fits in a line is done after the tail and before
    /// deduplicating: two texts that differ only in what gets cut are the
    /// same box on screen, and giving them two different offsets would emit
    /// the same bytes twice. The other way around —trimming first— a
    /// 39-character line would eat its own `\|\^` and the box would be left
    /// waiting for an A that RM2k does not ask for.
    ///
    /// **The deduplication key carries the tail**, and it is not a detail:
    /// two boxes with the same text and different tails are two different
    /// boxes —one waits for the player and the other does not— and sharing
    /// an offset would make them last the same.
    ///
    /// **The waits in the middle are dropped here**, without waiting, and
    /// the colour, the speed and the instant text with them, listed as
    /// dropped: this is the box of a choice's options, an inn or a troop
    /// page, which the ROM draws plain. A `ShowMessage` goes through
    /// [`Messages::add_waiting`].
    pub fn add(&mut self, lines: &[String]) -> Step<usize> {
        let t = escape_tail(lines)?;
        let mut controls = Vec::new();
        let lines: Vec<String> = t
            .lines
            .iter()
            .map(|t| {
                t.chars()
                    .filter(|&c| match control_of(c) {
                        None => true,
                        Some(Control::Wait(_)) => false,
                        Some(_) => {
                            controls.push(with_wait_escapes(&c.to_string()));
                            false
                        }
                    })
                    .collect()
            })
            .collect();
        let at = self.store(lines, t.pauses, t.auto_close)?;
        self.dropped.extend(t.dropped);
        self.dropped.extend(controls);
        Ok(at)
    }

    /// The escapes the boxes added since the last call dropped, as written
    /// and in order: see [`escape_tail`]. The compiler takes them after
    /// each command that adds a box, to note them as losses of that command.
    /// They are kept only for a box that was stored: one that stops the page
    /// leaves none behind for the next command to take.
    pub fn take_dropped(&mut self) -> Vec<String> {
        std::mem::take(&mut self.dropped)
    }

    /// The letters the boxes added since the last call showed as their
    /// plain ASCII stand-ins, once each and in order: see [`Messages::add`].
    /// The compiler takes them with the dropped escapes, to note them as a
    /// loss of the command.
    pub fn take_plain(&mut self) -> Vec<char> {
        std::mem::take(&mut self.plain)
    }

    /// The same as [`Messages::add`], but the box **keeps its waits** in the
    /// middle —`\.`, `\|`, `\!`—, its colours, its speeds and its instant
    /// text, and the ROM does each one where it is as it types the box: the
    /// `ShowMessage`'s, with an `InputNumber` under it or not, which is the
    /// only window that does it in RM2k too. What is not a `ShowMessage`
    /// does not go through here: a choice's box is composed with another
    /// opcode watching it, and the troops' is drawn by the battle, which does not know how to stop: see
    /// [`Messages::of_a_battle`].
    pub fn add_waiting(&mut self, lines: &[String]) -> Step<usize> {
        if self.untyped {
            return self.add(lines);
        }
        let t = escape_tail(lines)?;
        let at = self.store(t.lines, t.pauses, t.auto_close)?;
        self.dropped.extend(t.dropped);
        Ok(at)
    }

    fn store(&mut self, lines: Vec<String>, pauses: usize, auto_close: bool) -> Step<usize> {
        // A letter the console's font does not have —RM2k's has Latin-1, the
        // console's only ASCII— is shown as its plain stand-in, `é` as `e`,
        // before trimming, because `ß` and `…` take more than one letter.
        let mut plain = Vec::new();
        let lines: Vec<String> = lines
            .iter()
            .take(self.window.lines)
            .map(|t| {
                let (t, letters) = plain_text_but(t, |c| self.window.carried_index(c).is_some());
                plain.extend(letters);
                self.window.fit(&t)
            })
            .collect();
        // One without a stand-in still stops this page and not the game.
        if lines.iter().any(|t| units(t, self.window).is_err()) {
            return Err(Stop::Cannot);
        }
        for c in plain {
            if !self.plain.contains(&c) {
                self.plain.push(c);
            }
        }
        let key = (lines, pauses, auto_close);
        if let Some(&w) = self.where_.get(&key) {
            return Ok(self.operand(w));
        }
        while !self.data.len().is_multiple_of(self.step) {
            self.data.push(0);
        }
        let w = self.data.len();
        let bytes = message_bytes(&key.0, pauses, auto_close, self.window, &self.pairs)
            .map_err(Stop::Fatal)?;
        self.data.extend(bytes);
        if self.capped && w / self.step > 0xFFFF {
            return Err(Stop::Fatal(Bad::new(format!(
                "this ROM's messages are {} bytes and the OP_MESSAGE operand is 16 bits, counting by {} bytes",
                self.data.len(),
                self.step
            ))));
        }
        self.texts.insert(w, key.0.clone());
        self.where_.insert(key, w);
        Ok(self.operand(w))
    }

    /// The offset as the bytecode carries it. Past the cap it only happens
    /// while `measuring`, and there it wraps to 16 bits on purpose: that
    /// pass's bytecode is thrown away —only its texts are kept—, but the
    /// compiler still writes each offset in a word, and a value that does not
    /// fit would make every box past the reach "not compile", stopping a common
    /// event the plan said compiles. The word's length is all that pass
    /// needs, and wrapping keeps it.
    fn operand(&self, w: usize) -> usize {
        let at = w / self.step;
        if self.capped {
            at
        } else {
            at & 0xFFFF
        }
    }

    pub fn mark(&self) -> usize {
        self.data.len()
    }

    /// Undoes what was added since `mark`: a page that is cut at its last
    /// command leaves none of its texts behind.
    ///
    /// It is needed because a page is compiled command by command and can be
    /// cut at the last one: without this, the text of all the pages that
    /// **do not** compile would stay in the cartridge anyway. It is not a
    /// micro-optimization, it is the whole game's 161 KB against the few
    /// that are needed.
    pub fn rewind(&mut self, mark: usize) {
        self.data.truncate(mark);
        self.where_.retain(|_, v| *v < mark);
        self.texts.retain(|k, _| *k < mark);
    }

    /// How many distinct boxes it holds.
    pub fn count(&self) -> usize {
        self.texts.len()
    }

    /// The block, never empty: the assembler needs the label resolved even
    /// if the ROM never reads it.
    pub fn bytes(&self) -> Vec<u8> {
        if self.data.is_empty() {
            vec![0]
        } else {
            self.data.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Window = Window::columns(39, 4);

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn the_tail_comes_off_and_says_how_long_the_box_lasts() {
        let t = escape_tail(&s(&["Hi", "there\\| \\|\\^"])).unwrap();
        assert_eq!(
            (t.lines, t.pauses, t.auto_close),
            (s(&["Hi", "there"]), 2, true)
        );
        let middle = format!("a {} b", rm2k_snes_text::refit::wait_mark('|'));
        assert_eq!(escape_tail(&s(&["a \\| b"])).unwrap().lines, vec![middle]);
        let t = escape_tail(&s(&["\\V[1]"])).unwrap();
        assert_eq!((t.lines, t.dropped), (s(&[""]), s(&["\\V[1]"])));
    }

    #[test]
    fn a_box_is_stored_once_and_rewinding_forgets_it() {
        let mut m = Messages::new(4, WINDOW);
        assert_eq!(m.add(&s(&["A"])).ok(), Some(0));
        let mark = m.mark();
        assert_eq!(m.add(&s(&["BB"])).ok(), Some(1));
        assert_eq!(m.add(&s(&["A"])).ok(), Some(0));
        m.rewind(mark);
        assert_eq!(m.count(), 1);
        assert_eq!(m.add(&s(&["C"])).ok(), Some(1));
        assert_eq!(m.bytes(), [1, 1, 33, 0, 1, 1, 35]);
    }
    /// A letter the console's font does not have —RM2k's has Latin-1, and
    /// the games in Spanish or German use it— is shown as its plain ASCII
    /// stand-in, and the compiler takes which ones to note them as a loss.
    /// Until 2026-10-16 it stopped the page, which left out most of the
    /// talk of Zounds and Vampires Dawn.
    #[test]
    fn a_letter_the_font_does_not_have_is_shown_plain() {
        let mut m = Messages::new(1, WINDOW);
        let at = m.add(&s(&["¿Côte?", "Weiß…"])).ok().unwrap();
        assert_eq!(m.take_plain(), ['¿', 'ô', 'ß', '…']);
        assert!(m.take_plain().is_empty());
        // The same box as the one written plain: one offset, one copy.
        assert_eq!(m.add(&s(&["?Cote?", "Weiss..."])).ok(), Some(at));
        assert_eq!(m.count(), 1);
    }

    /// `ß` and `…` take more than one letter, so the stand-in goes before
    /// the line is trimmed to the window: what does not fit is cut.
    #[test]
    fn a_stand_in_is_trimmed_to_the_window_like_any_letter() {
        let mut m = Messages::new(1, Window::columns(4, 4));
        let at = m.add(&s(&["aß…"])).ok().unwrap();
        assert_eq!(m.texts[&at], s(&["ass."]));
    }

    /// A window whose font draws `é` (5), `ñ` (6) and `ß` (5).
    fn latin_window() -> Window {
        let mut w = WINDOW;
        for (c, a) in [('é', 5), ('ñ', 6), ('ß', 5)] {
            w.latin[latin_slot(c).unwrap()] = a;
        }
        w
    }

    /// A letter the cartridge draws is its index after the console's 96,
    /// and the pairs start past it; one the font draws and the cartridge
    /// does not is shown plain, as one the font lacks.
    #[test]
    fn a_carried_letter_is_drawn_and_the_rest_plain() {
        let w = latin_window().carrying(&['ñ', 'ô', 'é']);
        // `ô` the font does not draw: left out.
        assert_eq!(w.letters(), ['ñ', 'é']);
        assert_eq!(w.pair_first(), PAIR_FIRST + 2);
        assert_eq!(w.advance('ñ'), 6);
        assert_eq!(w.measure().of("ñé"), 11);
        assert_eq!(w.measure().of("ß"), w.measure().of("ss"));
        let mut m = Messages::new(1, w);
        let at = m.add(&s(&["ñéßô"])).ok().unwrap();
        assert_eq!(m.data[at..], [1, 5, 96, 97, 83, 83, 79]);
        assert_eq!(m.take_plain(), ['ß', 'ô']);
    }

    /// The gathering pass draws every letter the font has, and counts the
    /// ones its boxes use, the most used first; the pairs are then chosen
    /// for the boxes as the cartridge writes them.
    /// With every Latin-1 letter and every icon drawn, the gathering pass
    /// still counts `$g`, whose left half's index is 256.
    #[test]
    fn the_gathering_pass_counts_past_a_byte() {
        let mut w = WINDOW;
        w.latin = [5; LETTER_SLOTS];
        let mut m = Messages::measuring(1, w.carrying_all());
        m.add(&s(&["$g"])).ok().unwrap();
        assert_eq!(m.letters_used(), exfont::halves(32));
    }

    #[test]
    fn the_gathering_pass_says_which_letters_the_boxes_use() {
        let mut m = Messages::measuring(1, latin_window().carrying_all());
        m.add(&s(&["ñé ß"])).ok().unwrap();
        m.add(&s(&["ññ"])).ok().unwrap();
        assert_eq!(m.letters_used(), ['ñ', 'ß', 'é']);
        let w = latin_window().carrying(&['ñ']);
        let pairs = m.choose_pairs_for(w).unwrap();
        assert_eq!(pairs.first(), PAIR_FIRST + 1);
        // Its letters are the ones the cartridge writes: `é` and `ß` as
        // their stand-ins, `ñ` as 96.
        assert!(!pairs.is_empty());
        assert!(pairs.bytes().iter().step_by(2).all(|&l| l < PAIR_FIRST + 1));
    }

    /// No more than [`LETTERS_MAX`]: each one takes a pair's value.
    #[test]
    fn no_more_letters_than_the_cap() {
        let mut w = WINDOW;
        w.latin = [5; LETTER_SLOTS];
        let all: Vec<char> = (0..LATIN_GLYPHS).filter_map(latin_char).collect();
        let w = w.carrying(&all);
        assert_eq!(w.letters().len(), LETTERS_MAX);
        assert_eq!(w.pair_first() as usize, PAIR_FIRST as usize + LETTERS_MAX);
        assert_eq!(w.letters()[0], '\u{a0}');
    }

    /// An icon is drawn as its two halves when the window carries them,
    /// which it does together or not at all, and dropped when it does not:
    /// Zounds' `\c[14]$JSonifal`.
    #[test]
    fn an_icon_goes_as_its_two_halves_or_not_at_all() {
        let mut w = latin_window();
        for half in exfont::halves(9).into_iter().chain(exfont::halves(13)) {
            w.latin[latin_slot(half).unwrap()] = exfont::HALF_ADVANCE;
        }
        let [l, r] = exfont::halves(9);
        let carrying = w.carrying(&[r, 'ñ']);
        assert_eq!(carrying.letters(), [l, r, 'ñ']);
        assert_eq!(carrying.measure().of(&format!("{l}{r}")), 12);
        let mut m = Messages::new(1, carrying);
        let at = m.add(&s(&["$JSon $N"])).ok().unwrap();
        assert_eq!(m.data[at..], [1, 6, 96, 97, 51, 79, 78, 0]);
        let n = exfont::halves(13)[0];
        assert_eq!(m.take_plain(), [n, exfont::halves(13)[1]]);
        // One place left: the icon does not go, and the letter after it does.
        let mut letters: Vec<char> = (0..LETTERS_MAX - 1).filter_map(latin_char).collect();
        letters.extend([l, 'ñ']);
        let mut full = w;
        full.latin[..LATIN_GLYPHS].fill(5);
        let full = full.carrying(&letters);
        assert!(!full.letters().contains(&l) && !full.letters().contains(&r));
        assert_eq!(full.letters().len(), LETTERS_MAX);
    }

    /// A letter with no stand-in still stops the page, and leaves no letter
    /// behind for the next command.
    #[test]
    fn a_letter_without_a_stand_in_stops_the_page() {
        let mut m = Messages::new(1, WINDOW);
        assert!(matches!(m.add(&s(&["é ア"])), Err(Stop::Cannot)));
        assert_eq!(m.count(), 0);
        assert!(m.take_plain().is_empty());
    }

    /// What a box drops is kept until the compiler takes it, and only if the
    /// box was stored: one that stops its page leaves nothing for the next.
    #[test]
    fn what_a_box_drops_is_taken_once_and_only_if_it_is_stored() {
        let mut m = Messages::new(1, WINDOW);
        assert!(m.add(&s(&["Cアte \\$"])).is_err());
        assert!(m.take_dropped().is_empty());
        m.add(&s(&["\\c[1]A\\c[0]"])).ok().unwrap();
        m.add_waiting(&s(&["B\\$", "\\_C"])).ok().unwrap();
        assert_eq!(m.take_dropped(), s(&["\\c[1]", "\\c[0]", "\\$", "\\_"]));
        assert!(m.take_dropped().is_empty());
    }

    #[test]
    fn two_boxes_with_the_same_text_and_another_tail_are_two() {
        // One waits for the player and the other does not.
        let mut m = Messages::new(1, WINDOW);
        let bare = m.add(&s(&["Ready?"])).ok().unwrap();
        let tailed = m.add(&s(&["Ready?\\|\\^"])).ok().unwrap();
        assert_ne!(bare, tailed);
        assert_eq!(m.data[bare], 1);
        assert_eq!(m.data[tailed], 1 | HEADER_AUTO_CLOSE | 1 << 4);
        assert_eq!(m.add(&s(&["Ready?\\|\\^"])).ok(), Some(tailed));
    }

    #[test]
    fn a_pair_is_one_byte_and_the_length_still_counts_letters() {
        // "e " and " t" are the two pairs; "the tee" is t, h, `e `, t, e, e:
        // the greedy split takes `e ` and so cannot take ` t`.
        let pairs = Pairs::from_table(vec![(69, 0), (0, 84)]);
        let mut m = Messages::with_pairs(1, WINDOW, pairs.clone());
        let at = m.add(&s(&["the tee"])).ok().unwrap();
        assert_eq!(m.data[at..], [1, 7, 84, 72, PAIR_FIRST, 84, 69, 69]);
        assert_eq!(pairs.bytes(), [69, 0, 0, 84]);
        // A line never borrows a letter from the next one.
        let at = m.add(&s(&["e", " t"])).ok().unwrap();
        assert_eq!(m.data[at..], [2, 1, 69, 2, PAIR_FIRST + 1]);
    }

    #[test]
    fn the_pairs_are_chosen_by_how_often_and_then_by_the_pair() {
        let mut m = Messages::measuring(4, WINDOW);
        m.add(&s(&["abab", "ba"])).ok().unwrap();
        let mark = m.mark();
        // One that is taken back does not count.
        m.add(&s(&["zzzzzzzz"])).ok().unwrap();
        m.rewind(mark);
        let pairs = m.choose_pairs().unwrap();
        // ab twice, ba twice: the tie goes to the smaller pair.
        assert_eq!(pairs.bytes(), [65, 66, 66, 65]);
        assert_eq!(pairs.len(), 2);
        let many = Messages::measuring(1, WINDOW);
        assert!(many.choose_pairs().unwrap().is_empty());
    }

    #[test]
    fn a_pair_never_takes_a_letter_from_each_side_of_a_variable() {
        // "ab" twice in a row, and the variable between the b and the a: the
        // pair "ba" is not there to count, and the line goes out as a pair,
        // the variable, and the pair again.
        let line = format!("ab{}ab", variable_mark(3));
        let mut m = Messages::measuring(1, WINDOW);
        m.add(std::slice::from_ref(&line)).ok().unwrap();
        let pairs = m.choose_pairs().unwrap();
        assert_eq!(pairs.bytes(), [65, 66]);
        let mut m = Messages::with_pairs(1, WINDOW, pairs);
        let at = m.add(&[line]).ok().unwrap();
        assert_eq!(m.data[at..], [1, 5, PAIR_FIRST, VARIABLE, 3, 0, PAIR_FIRST]);
        // Three fewer than when the font had 95 letters and there were no
        // waits nor names: the 96th letter is the cursor's blank, `WAIT`
        // took the value before `VARIABLE` and `NAME` the one before that.
        assert_eq!(PAIRS_MAX, 157);
    }

    #[test]
    fn a_wait_in_the_middle_is_a_byte_and_its_kind_and_counts_in_the_length() {
        let pairs = Pairs::from_table(vec![(65, 66)]);
        let mut m = Messages::with_pairs(1, WINDOW, pairs);
        // "ab\.ab" and a second line that ends in a key: the pair does not
        // cross the wait, and each wait is one more in its line's length.
        let at = m.add_waiting(&s(&["ab\\.ab", "c\\!"])).ok().unwrap();
        assert_eq!(
            m.data[at..],
            [
                2,
                5,
                PAIR_FIRST,
                CONTROL,
                WAIT_QUARTER,
                PAIR_FIRST,
                2,
                67,
                CONTROL,
                WAIT_KEY
            ]
        );
        let second = m.add_waiting(&s(&["x\\|y\\|\\^"])).ok().unwrap();
        assert_eq!(
            m.data[second..],
            [
                1 | HEADER_AUTO_CLOSE | 1 << 4,
                3,
                88,
                CONTROL,
                WAIT_SECOND,
                89
            ]
        );
        // Without waiting, the same box is the one without them.
        let plain = m.add(&s(&["ab\\.ab", "c\\!"])).ok().unwrap();
        assert_eq!(m.data[plain..], [2, 4, PAIR_FIRST, PAIR_FIRST, 1, 67]);
        assert_eq!(m.add(&s(&["abab", "c"])).ok(), Some(plain));
    }

    /// The colour, the speed and the instant text are a byte and which one,
    /// each one more in its line's length like a wait; a box that does not
    /// type them —a choice's options— drops them and says so.
    #[test]
    fn a_colour_and_a_speed_are_a_byte_and_which() {
        let mut m = Messages::new(1, WINDOW);
        let at = m
            .add_waiting(&s(&["\\c[5]A\\c[0] \\s[20]\\>B\\<"]))
            .ok()
            .unwrap();
        assert_eq!(
            m.data[at..],
            [
                1,
                8,
                CONTROL,
                COLOUR_FIRST + 5,
                33,
                CONTROL,
                COLOUR_FIRST,
                0,
                CONTROL,
                SPEED_FIRST + 20,
                CONTROL,
                INSTANT_ON,
                34,
                CONTROL,
                INSTANT_OFF
            ]
        );
        assert!(m.take_dropped().is_empty());
        let plain = m.add(&s(&["\\c[5]A\\c[0] \\s[20]B"])).ok().unwrap();
        assert_eq!(m.data[plain..], [1, 3, 33, 0, 34]);
        assert_eq!(m.take_dropped(), s(&["\\c[5]", "\\c[0]", "\\s[20]"]));
    }

    #[test]
    fn a_name_is_a_byte_and_its_actor_and_counts_one_letter() {
        let pairs = Pairs::from_table(vec![(65, 66)]);
        let mut m = Messages::with_pairs(1, WINDOW, pairs);
        // "ab", the leader's name, "ab": the pair does not cross the name.
        let at = m.add(&[format!("ab{}ab", name_mark(0))]).ok().unwrap();
        assert_eq!(m.data[at..], [1, 5, PAIR_FIRST, NAME, 0, PAIR_FIRST]);
        let at = m.add(&[format!("{}!", name_mark(7))]).ok().unwrap();
        assert_eq!(m.data[at..], [1, 2, NAME, 7, 1]);
    }

    #[test]
    fn a_wait_takes_no_room_in_the_line() {
        let full = "x".repeat(39);
        let mut m = Messages::new(1, WINDOW);
        let at = m.add_waiting(&[format!("{full}\\!")]).ok().unwrap();
        assert_eq!(m.data[at + 1] as usize, 39 + 1);
        assert_eq!(m.data[at + 1 + 1 + 39..], [CONTROL, WAIT_KEY]);
    }

    #[test]
    fn measuring_does_not_stop_at_the_operand() {
        let mut m = Messages::measuring(1, WINDOW);
        for k in 0..2000 {
            let line = format!("{k:>39}");
            assert!(m.add(&s(&[&line, &line])).is_ok());
        }
        assert!(m.mark() > 0x10000);
        let mut capped = Messages::new(1, WINDOW);
        let stopped = (0..2000).any(|k| {
            let line = format!("{k:>39}");
            matches!(capped.add(&s(&[&line, &line])), Err(Stop::Fatal(_)))
        });
        assert!(stopped);
    }

    #[test]
    fn the_tail_comes_off_before_the_line_is_trimmed() {
        // The other way around a full line would eat its own tail, and the
        // box would wait for a key RM2k does not ask for.
        let mut m = Messages::new(1, WINDOW);
        let full = "x".repeat(39);
        let at = m.add(&[format!("{full}\\|\\^")]).ok().unwrap();
        assert_eq!(m.data[at], 1 | HEADER_AUTO_CLOSE | 1 << 4);
        assert_eq!(m.data[at + 1] as usize, 39);
    }
}
