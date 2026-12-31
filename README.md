# Blish HUD (Linux / Nexus Fork)

This is a Linux-focused fork of [Blish HUD](https://github.com/blish-hud/Blish-HUD) bundled with an integrated [Raidcore Nexus](https://raidcore.gg/Nexus) addon (`blish_hud_nexus.dll`). It renders Blish HUD directly inside Guild Wars 2 via a DirectX 11 shared-texture overlay and automatically launches `Blish HUD.exe` inside the same Wine/Proton prefix as the game (making it easy to use on Linux desktops and Steam Deck).

## How to Use

1. Install [Raidcore Nexus](https://raidcore.gg/Nexus) in your Guild Wars 2 directory if you haven't already.
2. Download the latest `Blish-HUD-Nexus-*.zip` from the [Releases](https://github.com/Lyfts/Blish-HUD-Linux/releases) page.
3. Extract the contents of the zip directly into your `<Guild Wars 2>/addons/` folder so the layout looks like this:
   ```text
   <Guild Wars 2>/
   └── addons/
       ├── blish_hud_nexus.dll
       └── blish_hud/
           ├── Blish HUD.exe
           ├── ref.dat
           └── Content/
   ```
4. Start Guild Wars 2. Enable **Blish HUD (External DX11 Overlay)** in Nexus if needed — Blish HUD will launch automatically on startup.
5. To manually **Launch**, **Stop**, **Restart**, or toggle **Launch on startup**, open **Nexus Settings → Addons → Blish HUD (External DX11 Overlay)**.

For details on building or packaging the Nexus addon, see [`nexus-addon/README.md`](nexus-addon/README.md).

---

# Upstream Blish HUD
[![Discord](https://img.shields.io/discord/531175899588984842.svg?logo=discord&logoColor=%237289DA)](https://discord.gg/FYKN3qh)

**Visit our site:** https://blishhud.com

## Check our Setup Guide

[![Blish HUD Setup Video](https://img.youtube.com/vi/iLYYumF2SCY/0.jpg)](https://www.youtube.com/watch?v=iLYYumF2SCY)

## Download Blish HUD

You can download Blish HUD:
- Using the [direct download](https://github.com/blish-hud/Blish-HUD/releases/latest/download/Blish.HUD.zip) link.
- From our [Releases](https://github.com/blish-hud/Blish-HUD/releases) page here on GitHub.

### Need Help?

Visit our [#💢help](https://discord.gg/qJdUhdG) channel in Discord.

## Links of Interest

### Blish HUD Resources

- [BlishHUD.com](https://blishhud.com/) - Our website.
- [Blish HUD FAQ](https://blishhud.com/docs/user/faq) - Frequently asked questions.
- [Troubleshooting Guide](https://blishhud.com/docs/user/troubleshooting/) - Our troubleshooting guide.
- [Arcdps Blish HUD Integration](https://github.com/blish-hud/arcdps-bhud) - a plugin that uses the Arcdps Combat API and exposes some of the data to Blish HUD for compatible modules.

## For Developers

Pull requests are welcome. You are encouraged to join the discussion in the [Blish HUD #🔨core_discussion Discord channel](https://discord.gg/nGbd3kU).

### Build Requirements

#### Prerequisites

- [Visual Studio 2022 / 2026](https://visualstudio.microsoft.com/vs/) (Community Edition is fine)
- Individual Components that need to be installed in Visual Studio via the Visual Studio Installer:
  - .NET Core 3.1 Runtime 
  - .NET Framework 4.7.2 SDK
  - .NET Framework 4.7.2 targeting pack
  - Visual C++ Redistributable 2012

#### Instructions

1.  Clone the repo: `git clone -v --progress https://github.com/blish-hud/Blish-HUD.git`
2.  Launch the project solution (.sln file) in Visual Studio.
3.  Open menu: `Tools` -> `NuGet Package Manager` -> `Package Manager Settings`
4.  Go to `Package Sources` and check if `nuget.org` is available. If not, add a new one with name `nuget.org` and source `https://api.nuget.org/v3/index.json`
3.  In the `Solution Explorer` on the right click on the solution icon. In the context menu click `Restore NuGet Packages`.
4.  Right click the solution icon again and click `Build Solution`. 

### Module Development

- [Visual Studio 2019 Module Template](https://github.com/blish-hud/Module-Template)
- [Module Documentation](https://blishhud.com/docs/dev/)
- [Example Module](https://github.com/blish-hud/Example-Blish-HUD-Module/blob/master/README.md)

### Thanks

Thank you [JetBrains](https://www.jetbrains.com/?from=Blish%20HUD) for providing free open source licenses to our primary contributers.

### License

Licensed under the [MIT License](https://choosealicense.com/licenses/mit/)
