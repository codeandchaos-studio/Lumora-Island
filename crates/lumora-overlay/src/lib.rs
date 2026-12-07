pub mod physics;
pub mod state;

#[cfg(windows)]
mod backdrop;
#[cfg(windows)]
pub mod lan_drop;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
pub mod qr;
#[cfg(windows)]
mod renderer;
#[cfg(windows)]
mod renderer_v2;
#[cfg(windows)]
pub mod shelf_drop;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
pub mod updater_ui;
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
