//! `[debug] start`: none, one, and one of another shape.

use std::path::Path;

use rm2k_project::start::Start;
use rm2k_project::Project;

fn project(debug: &str) -> Project {
    Project::from_text(
        Path::new("/games/one"),
        &format!("[paths]\ndata = \"data\"\n{debug}"),
    )
    .unwrap()
}

#[test]
fn without_the_key_there_is_no_start() {
    assert_eq!(project("").debug_start().unwrap(), None);
    assert_eq!(
        project("[debug]\ndebug_map = true\n")
            .debug_start()
            .unwrap(),
        None
    );
}

#[test]
fn a_map_and_a_cell() {
    let p = project("[debug]\nstart = { map = 1000, x = 13, y = 9 }\n");
    assert_eq!(
        p.debug_start().unwrap(),
        Some(Start {
            map: 1000,
            x: 13,
            y: 9
        })
    );
}

#[test]
fn anything_else_is_refused_naming_the_key() {
    for wrong in [
        "start = 1000",
        "start = { map = 1000, x = 13 }",
        "start = { map = 1000, x = 13, y = \"9\" }",
        "start = { map = 1000, x = 13, y = 9, boat_x = 1 }",
    ] {
        let e = project(&format!("[debug]\n{wrong}\n"))
            .debug_start()
            .unwrap_err();
        assert!(e.0.contains("debug.start"), "{wrong}: {e}");
    }
}
