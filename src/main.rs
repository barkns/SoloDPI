#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod engine;
mod logger;
mod native_ui;
mod windows_apps;

use native_ui::{MAIN_WINDOW_CLASS, WM_TRAY_SHOW_MAIN};
use windows_apps::acquire_single_instance;

fn main() {
    let _instance_guard = match acquire_single_instance(MAIN_WINDOW_CLASS, WM_TRAY_SHOW_MAIN) {
        Some(h) => h,
        None => return,
    };

    let start_silent = std::env::args().any(|a| a.eq_ignore_ascii_case("--silent"));
    native_ui::run(start_silent);
}
