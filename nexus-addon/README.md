# Blish HUD for Raidcore Nexus

Integrated [Raidcore Nexus](https://raidcore.gg/Nexus) addon (`blish_hud_nexus.dll`) that combines:

1. **DX11 Shared-Texture Overlay Rendering** (`external-dx11-overlay` with the `for_nexus` feature) to hook Guild Wars 2's DirectX 11 `Present` call and composite Blish HUD's frame directly inside the game.
2. **Integrated Blish HUD Process Runner** to automatically launch, stop, and restart `Blish HUD.exe` targeting the host Guild Wars 2 process (`--pid <GW2_PID>`), controllable via a Nexus Quick Access icon, keybind (`ALT+SHIFT+B` by default), or **Nexus Settings -> Addons -> Blish HUD**.

## Installation Layout

Extract the release archive into your `<GW2>/addons/` folder so the directory layout matches:

```text
<GW2>/
└── addons/
    ├── blish_hud_nexus.dll
    └── blish_hud/
        ├── Blish HUD.exe
        ├── ref.dat
        ├── runner_config.json   (created when settings are changed)
        └── Content/
            └── ...
```

## Building

`.cargo/config.toml` configures the default target to `x86_64-pc-windows-msvc`.

### Windows (MSVC)

```powershell
cargo build --release
```

### Linux (Cross-compiling with `cargo-xwin`)

```bash
cargo xwin build --release --target x86_64-pc-windows-msvc
```

The compiled addon DLL is written to `target/x86_64-pc-windows-msvc/release/blish_hud_nexus.dll`.

## Credits

- **SorryQuick** — [`external-dx11-overlay`](https://github.com/SorryQuick/external-dx11-overlay) DX11 shared-texture overlay architecture
- **OlivierFortier (`0l1b0t`)** — [`gw2-executable-runner`](https://github.com/OlivierFortier/gw2-executable-runner) & Nexus integration helpers (`olibot.rs`)
- **herrfleischladen** — [`external-dx11-overlay-for-nexus`](https://github.com/herrfleischladen/external-dx11-overlay-for-nexus) packaging and Nexus integration
