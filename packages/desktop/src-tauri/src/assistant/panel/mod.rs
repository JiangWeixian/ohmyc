pub mod geometry;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
pub(crate) mod unsupported;

#[cfg(target_os = "macos")]
pub(super) use macos::{open_window, resize, restore_focus, work_area};
