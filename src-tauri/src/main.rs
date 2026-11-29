// Без цього рядка на Windows разом із програмою відкривалося б чорне консольне вікно.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    dvdino_lib::run()
}
