pub mod physics;
pub mod state;

#[cfg(windows)]
mod backdrop;
#[cfg(windows)]
pub mod desktop_tools;
#[cfg(windows)]
pub mod dock;
#[cfg(windows)]
pub mod glass;
#[cfg(windows)]
pub mod hardware;
#[cfg(windows)]
pub mod launcher;
#[cfg(windows)]
pub mod launchpad;
#[cfg(windows)]
pub mod lyrics;
#[cfg(windows)]
mod monitor;
#[cfg(windows)]
mod notch_pages;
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

#[cfg(windows)]
pub fn restore_windows_taskbar() {
    dock::restore_windows_taskbar();
}

#[cfg(not(windows))]
pub fn restore_windows_taskbar() {}

#[cfg(not(windows))]
pub fn run_overlay_blocking() {
    eprintln!("Lumora Island overlay is targeting Windows 10 and 11.");
}
