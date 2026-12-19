fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if keyloom_rune::tooling::is_tooling_invocation(&args) {
        let result = match keyloom_rune::tooling::keymap_arg(&args) {
            Some(path) if !keyloom_rune::tooling::ignores_editor_path(&args) => keyloom::run(path),
            _ => keyloom::run_ask(),
        };
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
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
