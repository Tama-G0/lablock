// Agen tanpa jendela konsol.
#![windows_subsystem = "windows"]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    lablock::agent::run();
}
