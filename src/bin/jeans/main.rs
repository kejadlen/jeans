fn main() -> std::process::ExitCode {
    jeans::run(std::env::args_os().skip(1).collect())
}
