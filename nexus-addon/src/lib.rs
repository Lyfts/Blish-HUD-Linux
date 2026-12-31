mod olibot;
mod runner;

fn load_addon() {
    external_dx11_overlay::attach(olibot::get_hinstance());
    runner::init::load();
}

fn unload_addon() {
    runner::init::unload();
    external_dx11_overlay::detatch();
}

nexus::export! {
    name: "Blish HUD (External DX11 Overlay)",
    signature: -0x7A8B9C2E,
    load: load_addon,
    unload: unload_addon,
    flags: nexus::AddonFlags::DisableHotloading,
    log_filter: "info",
}
