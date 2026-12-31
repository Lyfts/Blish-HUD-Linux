use super::manager::BLISH_MANAGER;
use nexus::{
    gui::{RenderType, register_render, render},
    imgui::{StyleVar, Ui},
};

const COLOR_GREEN: [f32; 4] = [0.3, 0.9, 0.3, 1.0];
const COLOR_GRAY: [f32; 4] = [0.7, 0.7, 0.7, 1.0];
const COLOR_RED: [f32; 4] = [1.0, 0.3, 0.3, 1.0];

pub fn setup_ui() {
    register_render(
        RenderType::OptionsRender,
        render!(|ui| {
            render_controls(ui);
        }),
    )
    .revert_on_unload();
}

fn render_controls(ui: &Ui) {
    let Some(manager) = BLISH_MANAGER.get() else {
        ui.text_colored(COLOR_RED, "Blish HUD manager is not initialized.");
        return;
    };

    let Ok(mut manager) = manager.lock() else {
        ui.text_colored(COLOR_RED, "Failed to acquire Blish HUD manager lock.");
        return;
    };

    let is_running = manager.is_running();
    let exe_exists = manager.exe_exists();

    ui.text("Status:");
    ui.same_line();
    if is_running {
        ui.text_colored(COLOR_GREEN, "Running");
    } else if exe_exists {
        ui.text_colored(COLOR_GRAY, "Not running");
    } else {
        ui.text_colored(COLOR_RED, "Blish HUD.exe not found");
    }

    ui.text_wrapped(format!("Path: {}", manager.exe_path().display()));
    ui.spacing();

    if is_running {
        if ui.button("Stop") {
            if let Err(err) = manager.stop() {
                log::error!("{err}");
            }
        }
        ui.same_line();
        if ui.button("Restart") {
            if let Err(err) = manager.restart() {
                log::error!("{err}");
            }
        }
    } else {
        let _alpha = (!exe_exists).then(|| ui.push_style_var(StyleVar::Alpha(0.5)));
        if ui.button("Launch") {
            if let Err(err) = manager.launch() {
                log::error!("{err}");
            }
        }
    }

    ui.spacing();

    let mut launch_on_startup = manager.launch_on_startup();
    if ui.checkbox("Launch on startup", &mut launch_on_startup) {
        if let Err(err) = manager.set_launch_on_startup(launch_on_startup) {
            log::error!("{err}");
        }
    }

    if let Some(err) = manager.last_error() {
        ui.spacing();
        ui.text_colored(COLOR_RED, err);
    }
}
