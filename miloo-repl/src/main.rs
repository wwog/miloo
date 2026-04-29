use miloo::{Engine, Value};
use rustyline::DefaultEditor;
use rustyline::error::ReadlineError;

fn main() {
    let mut engine = Engine::new();
    let mut rl = DefaultEditor::new().expect("failed to init readline");

    println!("miloo REPL  (Ctrl-D or Ctrl-C to exit, .exit to quit)");
    println!("           enter a blank line to submit a multi-line block");

    loop {
        let line = match rl.readline(">>> ") {
            Ok(l) => l,
            Err(ReadlineError::Interrupted) | Err(ReadlineError::Eof) => break,
            Err(e) => { eprintln!("readline error: {e}"); break; }
        };

        let trimmed = line.trim();
        if trimmed == ".exit" { break; }
        if trimmed.is_empty() { continue; }

        // Collect a block: if the line ends with `{` keep reading until balanced
        let src = if needs_continuation(&line) {
            let mut buf = line.clone();
            loop {
                match rl.readline("... ") {
                    Ok(cont) => {
                        buf.push('\n');
                        buf.push_str(&cont);
                        if !needs_continuation(&buf) { break; }
                    }
                    Err(_) => break,
                }
            }
            buf
        } else {
            line.clone()
        };

        if !src.trim().is_empty() {
            rl.add_history_entry(&src).ok();
        }

        match engine.eval(&src) {
            Ok(Value::Null) => {}
            Ok(v)           => println!("{v}"),
            Err(e)          => eprintln!("{e}"),
        }
    }
}

/// Returns true when open braces outnumber close braces — caller should keep reading.
fn needs_continuation(src: &str) -> bool {
    let mut depth: i32 = 0;
    for ch in src.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth > 0
}
