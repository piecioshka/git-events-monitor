#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    git_events_monitor_lib::run();
}
