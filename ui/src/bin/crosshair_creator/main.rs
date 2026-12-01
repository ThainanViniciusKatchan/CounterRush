#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

include!(concat!(env!("OUT_DIR"), "/crosshair_window.rs"));

mod controller;

fn main() {
    let window = CrosshairWindow::new().expect("Falha ao inicializar janela do Criador de Mira");
    controller::attach(&window);
    window
        .run()
        .expect("Falha ao executar loop da janela do Criador de Mira");
}
