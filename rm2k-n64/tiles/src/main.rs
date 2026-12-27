//! tiles <jobs>: for each line `chipset.png ids.txt out`, the drawings those
//! tile ids ask for, as RGBA, and for each id its four steps of animation.
use rm2k_render::{
    chipset::{cell, Atlas},
    picture::{read_rm2k, Picture},
};
use std::{collections::BTreeMap, env, fs, path::Path};
fn main() {
    for job in fs::read_to_string(env::args().nth(1).unwrap())
        .unwrap()
        .lines()
    {
        let f: Vec<&str> = job.split('\t').collect();
        let atlas = Atlas::new(&read_rm2k(Path::new(f[0])).unwrap());
        let (mut at, mut rgba, mut table) = (BTreeMap::new(), Vec::new(), String::new());
        for id in fs::read_to_string(f[1])
            .unwrap()
            .split_whitespace()
            .map(|n| n.parse::<i64>().unwrap())
        {
            table += &id.to_string();
            for s in 0..4 {
                let (w, a) = if id < 3000 { (s % 3, 0) } else { (0, s) };
                let k = *at.entry(cell(id, w, a)).or_insert_with(|| {
                    let mut p = Picture::transparent(16, 16);
                    atlas.draw_tile(&mut p, 0, 0, id, w, a);
                    rgba.extend_from_slice(&p.rgba);
                    rgba.len() / 1024 - 1
                });
                table += &format!(" {k}");
            }
            table += "\n";
        }
        fs::write(format!("{}.rgba", f[2]), &rgba).unwrap();
        fs::write(format!("{}.txt", f[2]), table).unwrap();
    }
}
