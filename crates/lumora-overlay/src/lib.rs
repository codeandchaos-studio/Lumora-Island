pub mod physics;
pub mod state;

#[cfg(windows)]
mod backdrop;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod renderer;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod watchers;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub fn run_overlay_blocking() {
    window::run_overlay_blocking();
}

#[cfg(not(windows))]
pub fn run_overlay_blocking() {
    eprintln!("Lumora Island overlay is targeting Windows 10 and 11.");
}
