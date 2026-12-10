// 发布版不弹出多余的控制台窗口，勿删
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    oxhorse_harness_lib::run()
}
