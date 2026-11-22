//! Native breeding rules for the Python ROM-oracle tests (one case per line).
use dwm_port::{breeding as b, data::Stats, game::PartyMonster};
use std::io::{self, BufRead};

fn bytes<const N: usize>(v: &[i32]) -> [u8; N] {
    std::array::from_fn(|i| v[i] as u8)
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    for line in io::stdin().lock().lines() {
        let line = line.expect("stdin");
        if line.trim().is_empty() {
            continue;
        }
        let v: Vec<i32> = line
            .split_whitespace()
            .map(|x| x.parse().expect("integer probe input"))
            .collect();
        let out = match mode.as_str() {
            // species a, species b, plus a, plus b, level a, level b
            "--resolve" => {
                let plus = b::offspring_plus(v[2], v[3], v[4], v[5]);
                let (id, plus) = b::resolve(v[0] as usize, v[1] as usize, plus);
                format!("{id} {plus}")
            }
            "--stat" => b::inherited_stat(v[0], v[1], v[2] as u8).to_string(),
            "--tendency" => b::inherited_tendency(v[0] as u8, v[1] as u8).to_string(),
            // plus, 27 child, 27 father, 27 mother, then RNG words
            "--resist" => {
                let mut words = v[82..].iter().map(|&w| w as u16);
                let out = b::inherit_resistances(
                    bytes(&v[1..28]),
                    bytes(&v[28..55]),
                    bytes(&v[55..82]),
                    v[0],
                    || words.next().expect("enough RNG words"),
                );
                out.map(|r| r.to_string()).join(" ")
            }
            // child species, father species, mother species, 8 + 8 learned
            "--candidates" => {
                let parent = |species: i32, learned: &[i32]| PartyMonster {
                    species: species as usize,
                    learned_skills: std::array::from_fn(|i| learned[i] as usize),
                    ..PartyMonster::default()
                };
                let list = b::offspring_candidates(
                    v[0] as usize,
                    &parent(v[1], &v[3..11]),
                    &parent(v[2], &v[11..19]),
                );
                list.map(|c| c.to_string()).join(" ")
            }
            // level, 6 stats, 8 learned, 25 candidates
            "--learn" => {
                let m = PartyMonster {
                    level: v[0],
                    stats: Stats::from_values(std::array::from_fn(|i| v[1 + i])),
                    learned_skills: std::array::from_fn(|i| v[7 + i] as usize),
                    ..PartyMonster::default()
                };
                match b::next_skill(&m, &bytes(&v[15..40]), &[]) {
                    None => "255 255 255".into(),
                    Some((id, b::Learn::Candidate(_))) => format!("{id} 0 255"),
                    Some((id, b::Learn::Upgrade(old))) => format!("{id} 1 {old}"),
                    Some((id, b::Learn::Combination)) => format!("{id} 2 255"),
                }
            }
            // plus, gold
            "--fee" => u8::from(v[1] as u32 >= b::hatch_fee(v[0])).to_string(),
            _ => panic!("unknown breeding probe mode {mode}"),
        };
        println!("{out}");
    }
}
