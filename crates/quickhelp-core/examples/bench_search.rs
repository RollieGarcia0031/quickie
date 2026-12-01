//! Informational search benchmark over 5,000 generated entries (SPEC 13).

use std::time::Instant;

use quickhelp_core::model::Command;
use quickhelp_core::search::{parse_query, search_commands, SearchIndex};
use serde_json::json;

const ENTRIES: usize = 5_000;
const RUNS: u32 = 10;

fn main() {
    let commands = generate(ENTRIES);
    let index = SearchIndex::new(&commands);
    let literal = parse_query("docker deploy");
    let regex = parse_query("/docker/i");

    println!("entries: {ENTRIES}");
    for (label, query) in [("literal", &literal), ("regex", &regex)] {
        // Warm up, then time the indexed path.
        let _ = search_commands(&commands, query);
        let start = Instant::now();
        let mut hits = 0;
        for _ in 0..RUNS {
            hits = index.search(&commands, query).len();
        }
        let each = start.elapsed() / RUNS;
        println!(
            "{label}: {:.3} ms/query ({hits} hits)",
            each.as_secs_f64() * 1000.0
        );
    }
}

fn generate(count: usize) -> Vec<Command> {
    const WORDS: [&str; 12] = [
        "docker", "git", "stash", "merge", "video", "audio", "ffmpeg", "deploy", "system",
        "cleanup", "web", "link",
    ];
    const CATEGORIES: [&str; 5] = ["Video", "Git", "Web", "System", "Uncategorized"];

    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    (0..count)
        .map(|number| {
            let title = format!(
                "{} {} {number}",
                WORDS[rng.next() % WORDS.len()],
                WORDS[rng.next() % WORDS.len()]
            );
            let command = format!(
                "{} --{} {number}",
                WORDS[rng.next() % WORDS.len()],
                WORDS[rng.next() % WORDS.len()]
            );
            let keywords: Vec<String> = (0..3)
                .map(|_| WORDS[rng.next() % WORDS.len()].to_string())
                .collect();
            Command::from_value(&json!({
                "title": title,
                "category": CATEGORIES[rng.next() % CATEGORIES.len()],
                "description": format!(
                    "{} {}",
                    WORDS[rng.next() % WORDS.len()],
                    WORDS[rng.next() % WORDS.len()]
                ),
                "command": command,
                "notes": format!("note {}", WORDS[rng.next() % WORDS.len()]),
                "keywords": keywords,
            }))
            .expect("generated command")
        })
        .collect()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize
    }
}
