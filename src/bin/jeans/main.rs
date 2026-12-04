fn main() -> miette::Result<()> {
    miette::set_panic_hook();
    jeans::run(std::env::args_os())?;
    Ok(())
}
