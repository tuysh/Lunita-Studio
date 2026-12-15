//! Reproducible CPU-only baseline. Deliberately excludes rendering, clipboard and I/O.
use lunita_domain::{Document, Draft, Selection};
use std::{hint::black_box, time::Instant};

fn main() {
    for (count, width) in [(50_000, 12), (50_000, 100), (50_000, 50_000), (500_000, 12)] {
        let s = manuscript(count, width);
        let mut paste = vec![];
        let mut type_one = vec![];
        for _ in 0..31 {
            let mut draft = Draft::new(Document::from("Original."));
            let start = Instant::now();
            draft.insert(black_box(&s), false);
            paste.push(start.elapsed().as_nanos());
            assert_eq!(draft.body().words(), count);
            draft.select(Selection::caret(draft.body().len() / 2));
            for _ in 0..100 {
                let start = Instant::now();
                draft.insert(black_box("á"), true);
                type_one.push(start.elapsed().as_nanos());
            }
            black_box(draft);
        }
        println!(
            "{count} words / {width} per paragraph · paste {} · one letter {}",
            summary(paste),
            summary(type_one)
        );
    }
}
fn summary(mut ns: Vec<u128>) -> String {
    ns.sort_unstable();
    let percentile = |p| ns[(ns.len() * p as usize).div_ceil(100) - 1] as f64 / 1000.;
    format!("p50 {:.2} µs, p95 {:.2} µs", percentile(50), percentile(95))
}

fn manuscript(count: usize, width: usize) -> String {
    let words =
        "La noche cubria el puerto mientras los barcos volvian a casa sin luces por el canal"
            .split_whitespace()
            .collect::<Vec<_>>();
    let mut s = String::with_capacity(count * 6);
    for ix in 0..count {
        if ix > 0 {
            s.push(if ix % width == 0 { '\n' } else { ' ' });
        }
        if ix % 13 == 0 {
            s.push_str(&ix.to_string());
        } else {
            s.push_str(words[ix % words.len()]);
        }
    }
    s
}
