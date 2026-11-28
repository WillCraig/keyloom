fn main() {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: keyloom <file.keymap>");
        std::process::exit(2);
    };
    if let Err(error) = keyloom::run(std::path::PathBuf::from(path)) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
