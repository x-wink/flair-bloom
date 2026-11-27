#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    if let Some(code) = win_driver::interception::child() {
        std::process::exit(code);
    }
    flair_bloom_lib::run();
}
