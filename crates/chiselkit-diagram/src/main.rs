//! One JSON request per input line, one JSON response per output line.

use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        writeln!(out, "{}", chiselkit_diagram::run(&line?))?;
    }
    Ok(())
}
