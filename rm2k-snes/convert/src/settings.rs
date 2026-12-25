//! The project file's settings, as JSON: what goes into a request as the
//! game declared it.
//!
//! A missing key is an error that names it, never a default: a default
//! here would be some other game's value. Except a list or a table whose
//! absence means "none" —`list_or_empty`, `table_or_empty`—, which no
//! project has to write empty.

use crate::fail::{Result, Stop};
use rm2k_project::Project;
use rm2k_snes_mapdata::request::MsuData;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A custom menu of the project: see [`Settings::menus`].
#[derive(Debug, Clone)]
pub struct CustomMenu {
    pub name: String,
    pub spec: Value,
}

impl CustomMenu {
    /// What the event compiler needs of it: the common event it replaces
    /// and the ones it runs before a page.
    pub fn hooks(&self) -> rm2k_snes_events::request::MenuHooks {
        let mut before = Vec::new();
        find_before(&self.spec, &mut before);
        before.sort();
        before.dedup();
        rm2k_snes_events::request::MenuHooks {
            replaces_common: self.replaces_common(),
            before: before.into_iter().map(|n| n as i32).collect(),
        }
    }

    /// The common event it replaces, if any.
    pub fn replaces_common(&self) -> Option<i32> {
        self.spec
            .get("replaces_common")
            .and_then(Value::as_i64)
            .map(|n| n as i32)
    }

    /// The variables it reads, which the cartridge has to keep: the
    /// conditions', the tables' and counters', and each `\V[n]`.
    pub fn variables(&self) -> Vec<i64> {
        let mut out = Vec::new();
        find_variables(&self.spec, None, &mut out);
        out.sort();
        out.dedup();
        out
    }

    /// The switches its conditions ask for, `{ switch = n }`, which the
    /// ROM's switch table has to hold: see `switch_top` in the event
    /// compiler.
    pub fn switches(&self) -> Vec<i64> {
        fn find(v: &Value, out: &mut Vec<i64>) {
            match v {
                Value::Object(o) => {
                    for (k, x) in o {
                        if k == "switch" {
                            out.extend(x.as_i64());
                        }
                        find(x, out);
                    }
                }
                Value::Array(a) => a.iter().for_each(|x| find(x, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        find(&self.spec, &mut out);
        out
    }
}

fn find_before(v: &Value, out: &mut Vec<i64>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                if k == "before" {
                    if let Some(n) = x.get("common").and_then(Value::as_i64) {
                        out.push(n);
                    }
                }
                find_before(x, out);
            }
        }
        Value::Array(a) => a.iter().for_each(|x| find_before(x, out)),
        _ => {}
    }
}

fn find_variables(v: &Value, key: Option<&str>, out: &mut Vec<i64>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                if k == "variable" {
                    if let Some(n) = x.as_i64() {
                        out.push(n);
                    }
                }
                find_variables(x, Some(k), out);
            }
        }
        Value::Array(a) => {
            // A table's rows are [name, variable, cap], a counter
            // [label, variable]; a cap "vN" is a variable too.
            if matches!(key, Some("rows") | Some("counters")) {
                for row in a {
                    if let Some(r) = row.as_array() {
                        if let Some(n) = r.get(1).and_then(Value::as_i64) {
                            out.push(n);
                        }
                        if let Some(n) = r
                            .get(2)
                            .and_then(Value::as_str)
                            .and_then(|s| s.strip_prefix('v'))
                            .and_then(|s| s.parse().ok())
                        {
                            out.push(n);
                        }
                    }
                }
            }
            a.iter().for_each(|x| find_variables(x, None, out));
        }
        Value::String(s) => {
            let mut rest = s.as_str();
            while let Some(at) = rest.find("\\V[").or_else(|| rest.find("\\v[")) {
                let after = &rest[at + 3..];
                if let Some(end) = after.find(']') {
                    if let Ok(n) = after[..end].parse() {
                        out.push(n);
                    }
                }
                rest = after;
            }
        }
        _ => {}
    }
}

pub struct Settings<'a> {
    pub project: &'a Project,
}

fn to_json(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::String(s.clone()),
        toml::Value::Integer(i) => Value::from(*i),
        toml::Value::Float(f) => {
            serde_json::Number::from_f64(*f).map_or(Value::Null, Value::Number)
        }
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Datetime(d) => Value::String(d.to_string()),
        toml::Value::Array(a) => Value::Array(a.iter().map(to_json).collect()),
        toml::Value::Table(t) => {
            let mut out = Map::new();
            for (k, v) in t {
                out.insert(k.clone(), to_json(v));
            }
            Value::Object(out)
        }
    }
}

impl<'a> Settings<'a> {
    /// A list setting that may be missing, and then is empty: see
    /// `Project::list_or_empty`, which says which settings may.
    pub fn list_or_empty(&self, keys: &[&str]) -> Result<Vec<Value>> {
        Ok(self
            .project
            .list_or_empty(keys)?
            .iter()
            .map(to_json)
            .collect())
    }

    /// A table setting that may be missing, and then is empty, as
    /// [`Settings::list_or_empty`].
    pub fn table_or_empty(&self, keys: &[&str]) -> Result<Value> {
        Ok(Value::Object(
            self.project
                .table_or_empty(keys)?
                .iter()
                .map(|(k, v)| (k.clone(), to_json(v)))
                .collect(),
        ))
    }

    /// A table setting, as an object in the file's order.
    pub fn table(&self, keys: &[&str]) -> Result<Value> {
        let t = self.project.table(keys)?;
        let mut out = Map::new();
        for (k, v) in t {
            out.insert(k.clone(), to_json(v));
        }
        Ok(Value::Object(out))
    }

    /// The battle terms the project gives over the database's, by liblcf's
    /// name, in `[battle.terms]`: none when it is missing, a knob at rest.
    /// See `battle_term` in the mapdata stage.
    pub fn battle_terms(&self) -> Result<BTreeMap<String, String>> {
        if self.project.value(&["battle", "terms"]).is_err() {
            return Ok(BTreeMap::new());
        }
        let mut out = BTreeMap::new();
        for (name, term) in self.project.table(&["battle", "terms"])? {
            let term = term.as_str().ok_or_else(|| {
                Stop::new(format!(
                    "`battle.terms.{name}` of the project file is not a text"
                ))
            })?;
            out.insert(name.clone(), term.to_string());
        }
        Ok(out)
    }

    /// The custom menus the project declares in `[menus]`: each one's
    /// name, its file —relative to the project file— and that file's
    /// contents as JSON, in the order they are written, which is the order
    /// the cartridge numbers them. None if there is no `[menus]`: a game
    /// without custom menus says nothing.
    pub fn menus(&self) -> Result<Vec<CustomMenu>> {
        let Some(table) = self.project.settings().get("menus") else {
            return Ok(Vec::new());
        };
        let table = table
            .as_table()
            .ok_or_else(|| Stop::new("`[menus]` of the project file is not a table"))?;
        let mut out = Vec::new();
        for (name, file) in table {
            let file = file
                .as_str()
                .ok_or_else(|| Stop::new(format!("`menus.{name}` is not the path of a file")))?;
            let path = self.project.directory().join(file);
            let text = std::fs::read_to_string(&path)
                .map_err(|e| Stop::new(format!("menu {name:?}: {}: {e}", path.display())))?;
            let parsed: toml::Table = toml::from_str(&text)
                .map_err(|e| Stop::new(format!("menu {name:?}: {}: {e}", path.display())))?;
            let spec = to_json(&toml::Value::Table(parsed));
            out.push(CustomMenu {
                name: name.clone(),
                spec,
            });
        }
        Ok(out)
    }

    pub fn string(&self, keys: &[&str]) -> Result<String> {
        Ok(self.project.string(keys)?.to_string())
    }

    /// `[rom] msu`: `"optional"`, or `"required"` for a game whose ROM
    /// does not reach without the `.msu`. **Missing is `"optional"`**,
    /// against this module's rule, because it is a knob at rest: what
    /// every game is, and what each one should go back to.
    ///
    /// The converter does not decide it by itself when the ROM runs out,
    /// and that is on purpose: needing the MSU-1 changes what the player
    /// needs —a console or emulator that has it, and the `.msu` next to
    /// the ROM—, and a map more must not change that without anyone
    /// deciding it. A game that does not fit says so, as always.
    pub fn msu(&self) -> Result<MsuData> {
        if self.project.value(&["rom", "msu"]).is_err() {
            return Ok(MsuData::Optional);
        }
        match self.project.string(&["rom", "msu"])? {
            "optional" => Ok(MsuData::Optional),
            "required" => Ok(MsuData::Required),
            other => Err(Stop::new(format!(
                "`[rom] msu` is {other:?}, and it can be \"optional\" or \"required\""
            ))),
        }
    }

    /// `[rom] poses_in_msu`: whether the characters' poses travel in the
    /// `.msu` and are read into WRAM as each map loads. Missing is no, for
    /// the same reason as [`Settings::msu`]: a read more at every load is
    /// for the game whose ROM does not hold them, and it says so.
    pub fn poses_in_msu(&self) -> Result<bool> {
        if self.project.value(&["rom", "poses_in_msu"]).is_err() {
            return Ok(false);
        }
        self.project
            .boolean(&["rom", "poses_in_msu"])
            .map_err(Into::into)
    }

    /// A text that ends up in the ROM as is: printable ASCII without
    /// quotes, exactly `length` long or at most `max_length`.
    pub fn ascii(
        &self,
        keys: &[&str],
        length: Option<usize>,
        max_length: Option<usize>,
    ) -> Result<String> {
        self.project
            .ascii(keys, length, max_length)
            .map(str::to_string)
            .map_err(|e| Stop::new(e.0))
    }
}

/// Whether a cartridge's poses go to the `.msu`: `asked`, and only where it
/// needs the MSU-1. One that boots without the `.msu` has to have them in the
/// ROM.
pub fn poses_go(asked: bool, msu: MsuData) -> Result<bool> {
    if asked && msu == MsuData::Optional {
        return Err(Stop::new(
            "`[rom] poses_in_msu` is on and the cartridge does not need the MSU-1: without the \
             `.msu` there would be no characters. It goes with `[rom] msu = \"required\"`",
        ));
    }
    Ok(asked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_poses_leave_the_rom_only_where_the_msu_1_is_required() {
        assert!(poses_go(true, MsuData::Required).unwrap());
        assert!(poses_go(true, MsuData::Everything).unwrap());
        assert!(!poses_go(false, MsuData::Optional).unwrap());
        let said = poses_go(true, MsuData::Optional).unwrap_err().to_string();
        assert!(said.contains("msu = \"required\""), "{said}");
    }
}
