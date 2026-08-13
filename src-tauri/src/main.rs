// GUI app: never allocate a console window (including debug / RunAs relaunch).
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() {
    zapret_panel_lib::run();
}
