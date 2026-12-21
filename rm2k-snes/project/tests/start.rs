//! `[maps] debug_start`: none, one, and one of another shape.

use std::path::Path;

use rm2k_project::start::Start;
use rm2k_project::Project;

fn project(maps: &str) -> Project {
    Project::from_text(Path::new("/games/one"), maps).unwrap()
}

#[test]
fn without_the_key_there_is_no_start() {
    assert_eq!(project("").debug_start().unwrap(), None);
    assert_eq!(
        project("[maps]\nadded = [1000]\n").debug_start().unwrap(),
        None
    );
}

#[test]
fn a_map_and_a_cell() {
    let p = project("[maps]\ndebug_start = { map = 1000, x = 13, y = 9 }\n");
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
        "debug_start = 1000",
        "debug_start = { map = 1000, x = 13 }",
        "debug_start = { map = 1000, x = 13, y = \"9\" }",
        "debug_start = { map = 1000, x = 13, y = 9, boat_x = 1 }",
    ] {
        let e = project(&format!("[maps]\n{wrong}\n"))
            .debug_start()
            .unwrap_err();
        assert!(e.0.contains("maps.debug_start"), "{wrong}: {e}");
    }
}
