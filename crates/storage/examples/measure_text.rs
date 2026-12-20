//! Linux microbenchmark. Each case opens the same synthetic book in a fresh
//! process. Its peak RSS includes opening the book, CPU covers only the loop.
use lunita_application::{Library, Workspace};
use lunita_domain::{Query, Replacements};
use lunita_storage::LocalLibrary;
use std::{env, fs, path::Path, process::Command, sync::Arc};

fn library(dir: &Path) -> LocalLibrary {
    LocalLibrary::new(dir.join("config"), dir.join("data"), dir.into())
}

fn main() {
    let mut args = env::args_os().skip(1);
    if let Some(dir) = args.next() {
        measure(Path::new(&dir), args.next().unwrap().to_str().unwrap());
        return;
    }

    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    {
        let mut book = library(dir)
            .create(&dir.join("sample.lun"), "Prueba")
            .unwrap();
        let id = book.active;
        let mut w = Workspace::new(book.project, id, book.body);
        let text =
            "La noche cubría el puerto y los barcos volvían a casa por el canal.\n".repeat(140_000);
        w.edit(id, |d| d.insert(&text, false));
        book.repository.save(&w.pending()).unwrap();
    }
    for case in ["stored", "pending", "scene", "replace", "compare"] {
        let status = Command::new(env::current_exe().unwrap())
            .arg(dir)
            .arg(case)
            .status()
            .unwrap();
        assert!(status.success());
    }
}

fn cpu_ns() -> u64 {
    fs::read_to_string("/proc/thread-self/schedstat")
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

fn measure(dir: &Path, case: &str) {
    let book = library(dir).open(&dir.join("sample.lun")).unwrap();
    let id = book.active;
    let mut w = Workspace::new(book.project, id, book.body);
    let original = w.current().unwrap().body().clone();
    w.edit(id, |d| d.insert("Preámbulo.\n", false));
    let pending = w.pending();
    let doc = w.current().unwrap().body();
    let query = Arc::new(Query::literal(if case == "replace" {
        "puerto"
    } else {
        "puerta"
    }));
    const RUNS: u64 = 5;
    let start = cpu_ns();
    for _ in 0..RUNS {
        match case {
            "stored" | "pending" => {
                let edits = (case == "pending").then_some(&pending);
                assert!(
                    book.repository
                        .search_query(&query, edits)
                        .unwrap()
                        .is_empty()
                );
            }
            "scene" => assert_eq!(
                Replacements::new(doc.clone(), Arc::clone(&query)).remaining(),
                0
            ),
            "replace" => {
                let mut pass = Replacements::new(doc.clone(), Arc::clone(&query));
                assert_eq!(pass.remaining(), 140_000);
                assert!(pass.replace_all("muelle").unwrap().changed());
                assert_eq!(pass.body().words(), doc.words());
            }
            "compare" => assert_eq!(doc.changes_since(&original).passages.len(), 1),
            _ => unreachable!(),
        }
    }
    let ms = (cpu_ns() - start) as f64 / RUNS as f64 / 1e6;
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let peak = status
        .lines()
        .find_map(|s| s.strip_prefix("VmHWM:"))
        .unwrap();
    println!("{case} {ms:.3} ms CPU/op, peak RSS {}", peak.trim());
}
