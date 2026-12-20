//! Map RLA-ES flags once so Spellbook can parse the embedded UTF-8 directly.
use std::{env, fs, io, path::PathBuf};

// Spellbook represents a flag with a single u16. Some RLA-ES flags share
// the first surrogate of their UTF-16 representation. Assign distinct BMP
// values to those flags in both inputs to avoid mixing unrelated affixes.
const FLAGS: &str = "🔭🔍💯📏🏅🥇🧠";
fn compatible(data: &str) -> String {
    assert!(
        !data.chars().any(|c| ('\u{e000}'..='\u{e006}').contains(&c)),
        "RLA-ES input already uses the reserved flag range"
    );
    data.chars()
        .map(|c| {
            if u32::from(c) <= 0xffff {
                return c;
            }
            let index = FLAGS
                .chars()
                .position(|f| f == c)
                .expect("known RLA-ES flag");
            char::from_u32(0xe000 + index as u32).unwrap()
        })
        .collect()
}

fn main() -> io::Result<()> {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in ["es.aff", "es.dic"] {
        let path = format!("assets/{name}");
        println!("cargo:rerun-if-changed={path}");
        let input = fs::read_to_string(path)?;
        fs::write(out.join(name), compatible(&input))?;
    }
    Ok(())
}
