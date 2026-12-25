//! The rule that finds the frames a game draws around its messages with
//! pictures, over a made-up dump: what it takes, what it leaves alone, and
//! what it writes over the commands. See `message_frames.rs`.

use ditto::dump::Dump;
use rm2k_render::picture::{write_png, Picture};
use rm2k_snes_convert::message_frames::{find, Frames};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// A dump of its own with its pictures, removed when dropped.
struct Scratch(PathBuf);

/// A picture 320 wide and `height` tall, opaque in `x0..x1`, `y0..y1`.
fn boxed(height: usize, (x0, y0, x1, y1): (usize, usize, usize, usize)) -> Picture {
    let mut p = Picture::transparent(320, height);
    p.put(
        x0,
        y0,
        &Picture::filled(x1 - x0, y1 - y0, [90, 60, 20, 255]),
    );
    p
}

impl Scratch {
    /// A game with those common events, by number, and one map with a page
    /// each of those. `Box` is a frame like Ib's, `Fill` one the size of
    /// the window, and `Half` covers too little.
    fn new(name: &str, commons: Value, pages: Vec<Value>) -> Scratch {
        let name = format!("convert-frames-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["maps", "db", "Picture", "FaceSet"] {
            std::fs::create_dir_all(dir.join("data").join(folder)).unwrap();
        }
        let write = |path: &str, value: &Value| {
            std::fs::write(dir.join("data").join(path), value.to_string()).unwrap()
        };
        write("ditto.json", &json!({"ditto": 2, "view": "resolved"}));
        write("maps.json", &json!({"maps": []}));
        let commons: Vec<Value> = commons
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, c)| json!({"id": id.parse::<i32>().unwrap(), "event_commands": c}))
            .collect();
        write("db/commonevents.json", &json!(commons));
        let pages: Vec<Value> = pages
            .iter()
            .map(|c| json!({"id": 1, "event_commands": c}))
            .collect();
        write(
            "maps/Map0001.json",
            &json!({"events": [{"id": 1, "pages": pages}]}),
        );
        let picture = |name: &str, p: Picture| {
            write_png(&dir.join("data/Picture").join(format!("{name}.png")), &p).unwrap()
        };
        picture("Box", boxed(80, (80, 18, 316, 77)));
        picture("Fill", boxed(80, (0, 0, 320, 80)));
        picture("Half", boxed(80, (80, 18, 240, 77)));
        // Portraits, as big as Ib's, and one that stops short of the face;
        // and a FaceSet with one face, the first.
        for name in ["Ana", "Leo"] {
            picture(name, Picture::filled(72, 71, [200, 90, 60, 255]));
        }
        picture("Small", Picture::filled(40, 40, [200, 90, 60, 255]));
        let mut faces = Picture::transparent(192, 192);
        faces.put(0, 0, &Picture::filled(48, 48, [9, 9, 9, 255]));
        write_png(&dir.join("data/FaceSet/Faces.png"), &faces).unwrap();
        Scratch(dir)
    }

    fn find(&self, left_out: &[&str]) -> (PathBuf, Frames) {
        self.find_with_faces(left_out, &[])
    }

    /// With the portraits of the maps of `as_faces` turned into faces.
    fn find_with_faces(&self, left_out: &[&str], as_faces: &[i32]) -> (PathBuf, Frames) {
        let data = self.0.join("data");
        let left_out: Vec<String> = left_out.iter().map(|s| s.to_string()).collect();
        let into = self.0.join("made");
        find(
            &data,
            &data,
            &Default::default(),
            &left_out,
            &as_faces.iter().copied().collect(),
            &into,
        )
        .unwrap()
    }

    /// The same, where nothing is a frame: the dump is the game's own.
    fn finds_none(&self, left_out: &[&str]) -> String {
        let (dump, frames) = self.find(left_out);
        assert_eq!(dump, self.0.join("data"), "{:?}", frames.says);
        assert!(frames.windows.is_empty());
        frames.says.join("\n")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn options(bare: i32, position: i32) -> Value {
    json!({"code": "MessageOptions", "parameters": [bare, position, 0, 0]})
}

fn show(name: &str, number: i32, y: i32) -> Value {
    json!({"code": "ShowPicture", "string": name,
           "parameters": [number, 0, 160, y, 0, 100, 0, 1, 100, 100, 100, 100, 0, 0]})
}

fn moved(number: i32, y: i32, tenths: i32, wait: i32) -> Value {
    json!({"code": "MovePicture",
           "parameters": [number, 0, 160, y, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0, tenths, wait]})
}

fn erase(number: i32) -> Value {
    json!({"code": "ErasePicture", "parameters": [number]})
}

fn says(text: &str) -> Value {
    json!({"code": "ShowMessage", "string": text})
}

fn call(id: i32) -> Value {
    json!({"code": "CallEvent", "parameters": [0, id, 0]})
}

/// Each command as its code and what tells it apart: its text, or its first
/// parameter.
fn read(commands: &Value) -> Vec<String> {
    let each = commands.as_array().unwrap().iter();
    each.map(|c| {
        let what = match c["string"].as_str() {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => c["parameters"][0].to_string(),
        };
        format!("{} {what}", c["code"].as_str().unwrap())
    })
    .collect()
}

fn common(dump: &Path, id: i32) -> Vec<String> {
    let all: Value = Dump::open(dump).unwrap().section("commonevents").unwrap();
    let mut all = all.as_array().unwrap().iter();
    let found = all.find(|c| c["id"] == id).unwrap();
    read(&found["event_commands"])
}

fn page(dump: &Path, page: usize) -> Vec<String> {
    let map = Dump::open(dump).unwrap().map_json(1).unwrap();
    read(&map["events"][0]["pages"][page]["event_commands"])
}

/// Ib's way: a common event puts the frame up and another takes it down,
/// and the page between them says something. The commands that show and
/// erase it are the window's, and nothing else changes.
#[test]
fn a_frame_shown_by_a_common_event_becomes_the_window() {
    let game = Scratch::new(
        "common",
        json!({"2": [options(1, 2), show("BOX", 10, 200)], "3": [options(0, 2), erase(10)]}),
        vec![json!([call(2), says("in it"), call(3), says("out of it")])],
    );
    let (dump, frames) = game.find(&[]);
    assert_ne!(dump, game.0.join("data"));
    let [window] = &frames.windows[..] else {
        panic!("{:?}", frames.windows)
    };
    assert_eq!(window.name, "box");
    assert_eq!((window.pictures[0].x, window.pictures[0].y), (0, 0));
    assert_eq!(
        common(&dump, 2),
        ["MessageOptions 1", "ChangeSystemGraphics @frame-2:box"]
    );
    assert_eq!(
        common(&dump, 3),
        ["MessageOptions 0", "ChangeSystemGraphics @frame-"]
    );
    // The map has nothing of it, and is the game's own file.
    let map = dump.join("maps");
    assert!(std::fs::symlink_metadata(map).unwrap().is_symlink());
    assert!(frames.says[0].contains("'box' is the message window at the bottom, on 1 map: 1"));
}

/// Unterwegs in Düsterburg's: a frame over its fill, both fading in and
/// out. The window is the two, the lower number below, and goes up with the
/// second; a fade is the wait it made.
#[test]
fn a_frame_over_its_fill_is_one_window_and_its_fades_are_waits() {
    let game = Scratch::new(
        "fill",
        json!({}),
        vec![json!([
            options(1, 1),
            show("Fill", 14, 120),
            show("Box", 15, 120),
            moved(14, 120, 3, 0),
            moved(15, 120, 3, 1),
            says("in it"),
            erase(15),
            erase(14),
        ])],
    );
    let (dump, frames) = game.find(&[]);
    assert_eq!(frames.windows.len(), 1);
    assert_eq!(frames.windows[0].name, "fill+box");
    assert_eq!(
        page(&dump, 0),
        [
            "MessageOptions 1",
            "Comment null",
            "ChangeSystemGraphics @frame-1:fill+box",
            "Comment null",
            "Wait 3",
            "ShowMessage in it",
            "ChangeSystemGraphics @frame-",
            "ChangeSystemGraphics @frame-"
        ]
    );
}

/// `commands` a step to the right, in a body.
fn inside(commands: Vec<Value>) -> Vec<Value> {
    let deeper = |mut c: Value| {
        c["indent"] = json!(c["indent"].as_i64().unwrap_or(0) + 1);
        c
    };
    commands.into_iter().map(deeper).collect()
}

/// A `ConditionalBranch` with those two sides.
fn either(yes: Vec<Value>, no: Vec<Value>) -> Vec<Value> {
    let marker = |code: &str| json!({"code": code, "parameters": [0, 1, 0]});
    let mut out = vec![marker("ConditionalBranch")];
    out.extend(inside(yes));
    out.push(marker("ElseBranch"));
    out.extend(inside(no));
    out.push(marker("EndBranch"));
    out
}

/// Unterwegs in Düsterburg's common event 39: a switch says whether the
/// frame and its fill go at the top or at the bottom, under the same two
/// numbers. Each side's is the window, and not only the last one's.
#[test]
fn a_frame_on_each_side_of_a_branch_is_the_window_on_both() {
    let at = |position: i32, y: i32| {
        vec![
            options(1, position),
            show("Box", 15, y),
            show("Fill", 14, y),
            moved(14, y, 2, 1),
        ]
    };
    let game = Scratch::new(
        "sides",
        json!({"39": either(at(0, 40), at(2, 200)), "40": [erase(15), erase(14)]}),
        vec![json!([call(39), says("in it"), call(40)])],
    );
    let (dump, frames) = game.find(&[]);
    assert_eq!(
        common(&dump, 39),
        [
            "ConditionalBranch 0",
            "MessageOptions 1",
            "Comment null",
            "ChangeSystemGraphics @frame-0:fill+box",
            "Wait 2",
            "ElseBranch 0",
            "MessageOptions 1",
            "Comment null",
            "ChangeSystemGraphics @frame-2:fill+box",
            "Wait 2",
            "EndBranch 0",
        ]
    );
    let says = frames.says.join("\n");
    for place in ["top", "bottom"] {
        assert!(says.contains(&format!("message window at the {place}, on 1 map: 1")));
    }
}

/// What one side of a branch puts up or takes down is not so on the other.
#[test]
fn a_side_starts_from_what_was_up_before_the_branch() {
    let mut commands = vec![options(1, 2), show("Box", 10, 200)];
    commands.extend(either(
        vec![erase(10), options(0, 2)],
        vec![says("in it"), erase(10)],
    ));
    let game = Scratch::new("before", json!({}), vec![json!(commands)]);
    let (dump, _) = game.find(&[]);
    assert_eq!(page(&dump, 0)[1], "ChangeSystemGraphics @frame-2:box");
}

/// A number the frame shares with another picture keeps its commands, and
/// the frame goes where they would have taken it away.
#[test]
fn a_number_with_other_pictures_keeps_its_commands() {
    let game = Scratch::new(
        "shared",
        json!({}),
        vec![
            json!([
                options(1, 2),
                show("Box", 10, 200),
                says("in it"),
                show("Half", 10, 40)
            ]),
            json!([show("Half", 10, 40), says("a picture"), erase(10)]),
            json!([erase(10)]),
        ],
    );
    let (dump, _) = game.find(&[]);
    assert_eq!(
        page(&dump, 0)[3..],
        ["ChangeSystemGraphics @frame-", "ShowPicture Half"]
    );
    // Not where it is known to be the other one.
    assert_eq!(page(&dump, 1)[2..], ["ErasePicture 10"]);
    assert_eq!(
        page(&dump, 2),
        ["ChangeSystemGraphics @frame-", "ErasePicture 10"]
    );
}

/// The same picture where no transparent message follows is not its frame
/// there, and stays a picture: Zounds shows the box of one menu under
/// another's own window.
#[test]
fn a_frame_shown_for_no_message_stays_a_picture_there() {
    let game = Scratch::new(
        "elsewhere",
        json!({}),
        vec![
            json!([
                options(1, 2),
                show("Box", 10, 200),
                says("in it"),
                erase(10)
            ]),
            json!([
                options(0, 2),
                show("Box", 9, 200),
                says("over it"),
                erase(9)
            ]),
        ],
    );
    let (dump, frames) = game.find(&[]);
    assert_eq!(page(&dump, 0)[1], "ChangeSystemGraphics @frame-2:box");
    assert_eq!(page(&dump, 1)[1], "ShowPicture Box");
    assert!(frames
        .says
        .join("\n")
        .contains("'box' stays a picture where"));
}

/// What is near the pattern and is not it, and what the log says of each.
#[test]
fn what_is_near_stays_a_picture_and_the_log_says_why() {
    let page = |commands: Value| Scratch::new("near", json!({}), vec![commands]);
    let in_it = || says("in it");

    // Less than 40 % of the window: a portrait, or a box half as wide.
    let game = page(json!([options(1, 2), show("Half", 10, 200), in_it()]));
    assert!(game.finds_none(&[]).contains("'half' 36 % on 1"));
    drop(game);
    // It slides into its place, as Sunset over Imdahl's.
    let slides = json!([
        options(1, 2),
        show("Box", 10, 260),
        moved(10, 200, 3, 1),
        in_it()
    ]);
    let game = page(slides);
    assert!(game.finds_none(&[]).contains("it moves to its place"));
    drop(game);
    // Under RM2k's own window it is only behind it.
    let game = page(json!([options(0, 2), show("Box", 10, 200), in_it()]));
    assert_eq!(game.finds_none(&[]), "");
    drop(game);
    // A bare message somewhere else than where it is.
    let game = page(json!([options(1, 0), show("Box", 10, 200), in_it()]));
    assert_eq!(game.finds_none(&[]), "");
    drop(game);
    // And one the project says is not.
    let game = page(json!([options(1, 2), show("Box", 10, 200), in_it()]));
    assert!(game.finds_none(&["BOX"]).contains("not_message_frames"));
}

/// One command that shows the frame over one fill in one call and another
/// in the next has no one window, so neither is taken.
#[test]
fn a_command_over_different_fills_is_left_alone() {
    let game = Scratch::new(
        "unclear",
        json!({"2": [show("Box", 15, 200)]}),
        vec![
            json!([options(1, 2), show("Fill", 14, 200), call(2), says("in it")]),
            json!([options(1, 2), call(2), says("in it")]),
        ],
    );
    assert!(game
        .finds_none(&[])
        .contains("over different pictures each time"));
}

/// But one that is over different ones only until the next command puts the
/// fill up has one window: a page that takes the fill away and speaks in the
/// bare frame, as Unterwegs in Düsterburg's map 289, does not take the window
/// from every other.
#[test]
fn a_frame_alone_until_its_fill_goes_up_is_not_unclear() {
    let game = Scratch::new(
        "passing",
        json!({"36": [options(1, 2), show("Box", 15, 200), show("Fill", 14, 200)]}),
        vec![
            json!([call(36), says("in it"), call(36), says("again")]),
            json!([call(36), erase(14), says("with no fill")]),
        ],
    );
    let (dump, frames) = game.find(&[]);
    assert_eq!(frames.windows.len(), 2, "{:?}", frames.says);
    assert_eq!(
        common(&dump, 36)[2],
        "ChangeSystemGraphics @frame-2:fill+box"
    );
    assert_eq!(page(&dump, 1)[1], "ChangeSystemGraphics @frame-2:box");
}

/// A map the game gains after its dump with the frames was made is in the
/// next one: the test game's, on 2026-12-19, kept the maps it had when it was
/// first built, and every cartridge stopped at the new one.
#[test]
fn a_map_added_since_is_in_the_dump() {
    let game = Scratch::new(
        "added",
        json!({}),
        vec![json!([
            options(1, 2),
            show("Box", 10, 200),
            says("in it"),
            erase(10)
        ])],
    );
    let (before, _) = game.find(&[]);
    std::fs::write(game.0.join("data/maps/Map0002.json"), "{}").unwrap();
    let (after, _) = game.find(&[]);
    assert!(Dump::open(&before).unwrap().map_json(2).is_err());
    assert!(Dump::open(&after).unwrap().map_json(2).is_ok());
}

/// Common events that call each other, which is how a game loops: the walk
/// ends, however many ways through them there are.
#[test]
fn common_events_that_call_each_other_are_walked_once() {
    let all: Value = (1..9).map(call).collect();
    let commons: serde_json::Map<String, Value> =
        (1..9).map(|k| (k.to_string(), all.clone())).collect();
    let game = Scratch::new("loop", json!(commons), vec![json!([call(1)])]);
    assert_eq!(game.finds_none(&[]), "");
}

/// `ChangeFaceGraphic`: `Faces` has something to draw in its first face
/// alone.
fn face(name: &str, index: i32, right: i32) -> Value {
    json!({"code": "ChangeFaceGraphic", "string": name, "parameters": [index, right, 0]})
}

/// A portrait, where Ib shows them: the face's square is inside it.
fn portrait(name: &str, x: i32) -> Value {
    json!({"code": "ShowPicture", "string": name,
           "parameters": [11, 0, x, 200, 0, 100, 0, 0, 100, 100, 100, 100, 0, 0]})
}

/// Ib's two common events, the one that makes the room for the portrait and
/// the one that takes it all away.
fn ib() -> Value {
    json!({
        "2": [face("Faces", 3, 0), options(1, 2), show("Box", 10, 200)],
        "3": [face("", 0, 0), options(0, 2), erase(10), erase(11)],
    })
}

/// Each portrait of a page is the face of its messages, and the common
/// events that every map calls are left as they are: 2 sets its blank face
/// over the portrait's, so it is given again, and 3 clears it itself.
#[test]
fn a_portrait_with_no_room_is_the_message_s_face() {
    let game = Scratch::new(
        "portraits",
        ib(),
        vec![json!([
            call(2),
            portrait("Ana", 40),
            says("one"),
            portrait("Leo", 40),
            says("two"),
            call(2),
            says("two again"),
            call(3),
            says("nobody"),
        ])],
    );
    // Which are portraits is known from the start, and nothing is touched
    // until the conversion says they do not fit.
    let (dump, frames) = game.find(&[]);
    let shown: Vec<&(i32, String)> = frames.portraits.maps[&1].keys().collect();
    assert_eq!(shown, [&(11, "ana".into()), &(11, "leo".into())]);
    assert!(frames.portraits.as_faces.is_empty());
    assert_eq!(page(&dump, 0)[1], "ShowPicture Ana");

    let (dump, frames) = game.find_with_faces(&[], &[1]);
    assert_eq!(frames.portraits.as_faces, [1].into());
    assert_eq!(
        page(&dump, 0),
        [
            "CallEvent 0",
            "ChangeFaceGraphic @portrait:ana",
            "ShowMessage one",
            "ChangeFaceGraphic @portrait:leo",
            "ShowMessage two",
            "CallEvent 0",
            "ChangeFaceGraphic @portrait:leo",
            "ShowMessage two again",
            "CallEvent 0",
            "ShowMessage nobody",
        ]
    );
    assert_eq!(common(&dump, 3)[3], "ErasePicture 11");
}

/// The face goes when the picture does, and the blank one comes back, in
/// both sides of a branch and after a common event that only erases.
#[test]
fn the_blank_face_comes_back_when_the_portrait_goes() {
    let game = Scratch::new(
        "portraits-erased",
        json!({"4": [erase(11)]}),
        vec![json!([
            face("Faces", 3, 0),
            options(1, 2),
            portrait("Ana", 40),
            says("one"),
            erase(11),
            erase(11),
            portrait("Ana", 40),
            call(4),
            says("nobody"),
        ])],
    );
    let (dump, _) = game.find_with_faces(&[], &[1]);
    assert_eq!(
        page(&dump, 0)[2..],
        [
            "ChangeFaceGraphic @portrait:ana",
            "ShowMessage one",
            "ErasePicture 11",
            "ChangeFaceGraphic Faces",
            "ErasePicture 11",
            "ChangeFaceGraphic Faces",
            "ChangeFaceGraphic @portrait:ana",
            "CallEvent 0",
            "ChangeFaceGraphic Faces",
            "ShowMessage nobody",
        ]
    );
}

/// What is no portrait: with no blank face there is no place kept for it,
/// nor with one that draws something; nor at the other side of the window,
/// nor one that does not cover the face's square, nor one under the text.
#[test]
fn a_picture_where_no_face_would_go_is_no_portrait() {
    let bare = |face: Value, shown: Value| json!([face, options(1, 2), shown, says("a line")]);
    for (n, page) in [
        bare(face("", 0, 0), portrait("Ana", 40)),
        bare(face("Faces", 0, 0), portrait("Ana", 40)),
        bare(face("Missing", 3, 0), portrait("Ana", 40)),
        bare(face("Faces", 3, 1), portrait("Ana", 40)),
        bare(face("Faces", 3, 0), portrait("Ana", 280)),
        bare(face("Faces", 3, 0), portrait("Small", 40)),
        bare(face("Faces", 3, 0), portrait("Ana", 60)),
    ]
    .into_iter()
    .enumerate()
    {
        let game = Scratch::new(&format!("no-portrait-{n}"), json!({}), vec![page]);
        let (dump, frames) = game.find_with_faces(&[], &[1]);
        assert!(frames.portraits.maps.is_empty(), "{n}");
        assert_eq!(dump, game.0.join("data"), "{n}");
    }
    // And the right face's is one.
    let page = bare(face("Faces", 3, 1), portrait("Ana", 280));
    let game = Scratch::new("right-portrait", json!({}), vec![page]);
    let (dump, _) = game.find_with_faces(&[], &[1]);
    let map = Dump::open(&dump).unwrap().map_json(1).unwrap();
    let c = &map["events"][0]["pages"][0]["event_commands"][2];
    assert_eq!(c["string"], "@portrait:ana");
    assert_eq!(c["parameters"], json!([0, 1, 0]));
}

/// A portrait a common event shows is of whatever map it runs on: a
/// picture, and said.
#[test]
fn a_common_event_s_portrait_stays_a_picture() {
    let mut commons = ib();
    commons["24"] = json!([call(2), portrait("Ana", 40), says("one"), call(3)]);
    let game = Scratch::new("portrait-common", commons, vec![json!([says("a line")])]);
    let (dump, frames) = game.find_with_faces(&[], &[1]);
    assert_eq!(common(&dump, 24)[1], "ShowPicture Ana");
    assert!(frames.portraits.maps.is_empty());
    assert!(frames.says.iter().any(|l| l.contains("common events 24")));
}
