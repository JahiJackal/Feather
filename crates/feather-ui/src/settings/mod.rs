pub mod chat;
mod edits;
mod fpm_report;
pub mod fpm_tab;
#[cfg(windows)]
pub mod installation;
pub mod matching;
pub mod preferences;
pub mod search;
mod tabs;
pub use tabs::SettingsTab;
pub mod theme;
pub mod uploader;
