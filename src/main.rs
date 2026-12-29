//! calculator — a small scientific calculator in Rust.
//!
//! Usage:
//! - `calculator`              → launch the GUI
//! - `calculator "2 + 3 * 4"`  → evaluate a single expression
//! - `calculator --repl`       → interactive terminal REPL
//! - `calculator --help`       → show help

use calculator::{engine, repl, Calc};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        Some("-h" | "--help" | "help") => {
            print_usage();
            return;
        }
        Some("--repl" | "repl") => {
            repl::run_repl();
            return;
        }
        _ => {}
    }

    if args.is_empty() {
        // No arguments: launch the GUI.
        if let Err(e) = calculator::gui::run() {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return;
    }

    // One-shot: evaluate the joined arguments.
    let input = args.join(" ");
    let calc = Calc::new();
    match calc.eval(&input) {
        Ok(v) => println!("{}", engine::format_value(&v)),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

fn print_usage() {
    println!(
        "calculator — a small scientific calculator in Rust\n\
         \n\
         Usage:\n\
         \x20 calculator                  launch the GUI\n\
         \x20 calculator \"2 + 3 * 4\"      evaluate a single expression\n\
         \x20 calculator --repl           interactive terminal REPL\n\
         \x20 calculator --help           show this help\n\
         \n\
         Expressions:  +  -  *  /  %  ^  ( )   functions: sqrt sin cos tan asin acos atan\n\
         \x20            log ln exp abs floor ceil round sign pow min max   constants: pi e\n\
         \x20            variables: x = 5 then x * 2   angle mode: deg / rad"
    );
}
