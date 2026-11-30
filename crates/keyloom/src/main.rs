fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match keyloom::launch(&args) {
        keyloom::Launch::Gui(path) => {
            if let Err(error) = keyloom::run(path) {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        keyloom::Launch::Ask => {
            if let Err(error) = keyloom::run_ask() {
                eprintln!("{error}");
                std::process::exit(1);
            }
        }
        keyloom::Launch::Finished {
            code,
            stdout,
            stderr,
        } => {
            print!("{stdout}");
            eprint!("{stderr}");
            if code != 0 {
                std::process::exit(code);
            }
        }
    }
}
