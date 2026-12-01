//! Usage: ooxml-compare <a.pptx> <b.pptx>
//! Prints every part difference and exits 1 when there is any.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [a, b] = args.as_slice() else {
        eprintln!("usage: ooxml-compare <a.pptx> <b.pptx>");
        return ExitCode::from(2);
    };
    let read = |p: &str| std::fs::read(p).map_err(|e| format!("{p}: {e}"));
    let result = read(a)
        .and_then(|x| read(b).map(|y| (x, y)))
        .and_then(|(x, y)| typecore_ooxml_compare::diff_packages(&x, &y).map_err(|e| e.to_string()));
    match result {
        Ok(diffs) => {
            for d in &diffs {
                println!("{}: {}", d.part, d.detail);
            }
            println!("{} difference(s)", diffs.len());
            if diffs.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
