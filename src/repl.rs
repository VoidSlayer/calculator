//! Interactive terminal REPL.

use std::io::{self, BufRead, Write};

use crate::engine::format_value;
use crate::Calc;

fn print_help() {
    println!(
        "Expressions:  +  -  *  /  %  ^   ( )   e.g.  2 + 3 * 4,  2 ^ 10,  (1 + 2) / 3"
    );
    println!("Functions:  sqrt  sin  cos  tan  asin  acos  atan");
    println!("            log (base 10)  ln  exp  abs  floor  ceil  round  sign");
    println!("            pow(a, b)  min(a, b)  max(a, b)");
    println!("Constants:  pi  e");
    println!("Variables:  x = 5   then   x * 2     (ans = last result)");
    println!("Angle mode: deg / rad   (trig functions)");
    println!("Commands:   help  clear  deg  rad  quit");
}

pub fn run_repl() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut calc = Calc::new();

    println!("Rust calculator — type an expression, `help` for help, `quit` to exit.");

    loop {
        let mode = if calc.deg_mode { "deg" } else { "rad" };
        print!("[{}] > ", mode);
        stdout.flush().unwrap();

        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                eprintln!("read error: {e}");
                break;
            }
        }

        let input = line.trim();
        if input.is_empty() {
            continue;
        }

        match input {
            "q" | "quit" | "exit" => break,
            "help" | "?" => print_help(),
            "clear" | "cls" => {
                print!("\x1b[2J\x1b[1;1");
                stdout.flush().unwrap();
                continue;
            }
            "deg" => {
                calc.set_deg(true);
                continue;
            }
            "rad" => {
                calc.set_deg(false);
                continue;
            }
            _ => {}
        }

        if let Some((name, rhs)) = input.split_once('=') {
            let name = name.trim().to_lowercase();
            let valid = !name.is_empty()
                && name
                    .chars()
                    .next()
                    .map(|c| c.is_ascii_alphabetic() || c == '_')
                    .unwrap_or(false)
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !valid {
                eprintln!("error: invalid variable name");
                continue;
            }
            match calc.eval(rhs.trim()) {
                Ok(v) => {
                    if let Some(n) = v.as_num() {
                        calc.assign(&name, n);
                        println!("{name} = {}", format_value(&v));
                    } else {
                        eprintln!("error: only numbers can be assigned to variables");
                    }
                }
                Err(e) => eprintln!("error: {e}"),
            }
        } else {
            match calc.eval(input) {
                Ok(v) => {
                    if let Some(n) = v.as_num() {
                        calc.assign("ans", n);
                    }
                    println!("= {}", format_value(&v));
                }
                Err(e) => eprintln!("error: {e}"),
            }
        }
    }

    println!("Bye!");
}
