use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("guide") => match args.get(1).and_then(|name| jeans::guide(name)) {
            Some(text) => {
                print!("{text}");
                ExitCode::SUCCESS
            }
            None => {
                eprintln!("usage: jeans guide stakeholder|developer");
                ExitCode::FAILURE
            }
        },
        _ => {
            print!("{}", jeans::USAGE);
            ExitCode::SUCCESS
        }
    }
}
