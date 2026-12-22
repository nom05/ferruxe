//! Takes the terminal and panics. `tests/terminal.rs` checks what is left.

fn main() -> std::io::Result<()> {
    ferruxe::term::install_panic_hook();
    let _term = ferruxe::term::Term::new()?;
    panic!("a propósito");
}
