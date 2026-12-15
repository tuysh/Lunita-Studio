//! Reproducible CPU-only baseline. Deliberately excludes rendering, clipboard and I/O.
use lunita_domain::{Document, Draft, Selection};
use std::{hint::black_box, time::Instant};

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--replace") {
        replace_selection();
        return;
    }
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

fn replace_selection() {
    for count in [50_000, 500_000, 2_000_000] {
        let source = Document::from(manuscript(count, 12).as_str());
        let other = manuscript(count, 100);
        for (border, replacement) in [(0, "mar"), (100, "mar"), (0, other.as_str())] {
            let range = border..source.len() - border;
            let expected = if border == 0 {
                if replacement == "mar" { 1 } else { count }
            } else {
                Document::from(
                    format!(
                        "{}{}{}",
                        source.slice(0..border),
                        replacement,
                        source.slice(range.end..source.len())
                    )
                    .as_str(),
                )
                .words()
            };
            let mut durations = vec![];
            for _ in 0..31 {
                let mut draft = Draft::new(source.clone());
                draft.select(Selection {
                    anchor: range.start,
                    head: range.end,
                });
                let start = Instant::now();
                draft.insert(black_box(replacement), false);
                durations.push(start.elapsed().as_nanos());
                assert_eq!(draft.body().words(), expected);
                draft.undo();
                assert_eq!(draft.body().words(), count);
                assert_eq!(draft.selection().range(), range);
                black_box(draft);
            }
            println!(
                "{count} words, keep {border} chars per side, insert {} bytes · {}",
                replacement.len(),
                summary(durations)
            );
        }
    }
}
