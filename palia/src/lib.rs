use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub mod event;

pub fn game_clock(t: f32) -> (u32, u32) {
    let minutes = (t.rem_euclid(1.0) * 24.0 * 60.0).floor() as u32 % (24 * 60);
    (minutes / 60, minutes % 60)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inventory(HashMap<String, (i32, i32)>);

impl Inventory {
    pub fn from(map: HashMap<String, (i32, i32)>) -> Self {
        Self(map)
    }
    pub fn log(&self) {
        for (name, (unstarred, starred)) in &self.0 {
            match (unstarred, starred) {
                (0, 0) => continue,
                (u, 0) => println!("{name}: {u}"),
                (0, s) => println!("{name}*: {s}"),
                (u, s) => println!("{name}: {u},{s}"),
            }
        }
    }
    pub fn counts_of(&self, name: &str) -> (i32, i32) {
        *self.0.get(name).unwrap_or(&(0, 0))
    }
    pub fn total_count_of(&self, name: &str) -> i32 {
        let (u, s) = self.counts_of(name);
        u + s
    }
    pub fn unstarred_count_of(&self, name: &str) -> i32 {
        self.counts_of(name).0
    }
    pub fn starred_count_of(&self, name: &str) -> i32 {
        self.counts_of(name).1
    }
    pub fn subtract(&self, other: &Self) -> Self {
        let mut out = HashMap::new();
        let keys = self.0.keys().chain(other.0.keys());
        for name in keys {
            let (s_u, s_s) = self.counts_of(name);
            let (o_u, o_s) = other.counts_of(name);
            out.insert(name.to_string(), (s_u - o_u, s_s - o_s));
        }

        Inventory(out)
    }
    pub fn entries(&self) -> impl Iterator<Item = (&String, &(i32, i32))> {
        self.0.iter()
    }
    pub fn filter(&self, pat: Option<String>) -> impl Iterator<Item = (&String, &(i32, i32))> {
        self.0.iter().filter(move |(n, __)| {
            pat.as_ref()
                .is_none_or(|p| n.to_lowercase().contains(&p.to_lowercase()))
        })
    }
    pub fn dummy() -> Self {
        let mut items = HashMap::new();
        items.insert("Mottled Gobi".to_string(), (2, 4));
        items.insert("Chaapa Plushie".to_string(), (3, 7));
        items.insert("Standard Arrow".to_string(), (9, 15));
        items.insert("Sapwood Plank".to_string(), (0, 2));
        items.insert("Carrot".to_string(), (33, 1));
        Self(items)
    }
}
