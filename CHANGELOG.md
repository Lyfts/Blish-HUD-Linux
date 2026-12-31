# Blish HUD (Linux / Nexus Fork) Changelog

## v1.3.2-linux.6

### Fixed
- Prevented Blish HUD's hidden overlay window from stealing focus after alt-tabbing back to Guild Wars 2 (fixes needing to double-click the game window to regain control).

### Changed
- Replaced in-game changelog rendering in Settings → About with a **View Changelog** button linking to `CHANGELOG.md` on GitHub.

## v1.3.2-linux.5

### Added
- In-app auto-updater targeting `Lyfts/Blish-HUD-Linux` GitHub Releases with SHA-256 verification and Nexus package extraction.
- In-game notification prompting a Guild Wars 2 restart when `blish_hud_nexus.dll` is updated.
- Fork changelog (`CHANGELOG.md`) auto-populated into GitHub Releases, the update window, and the in-game About tab.

### Changed
- Removed upstream `versions.blishhud.com` update checks so the fork never attempts to update to upstream Windows builds.
- Allowed Blish HUD self-restart when launched by Raidcore Nexus with `--pid`.

## v1.3.2-linux.4

### Changed
- Optimized DX11 overlay rendering, shared-memory mouse input, and Blish HUD frame loop.

## v1.3.2-linux.3

### Fixed
- Applied Nexus corner icon offset inside `OverlayService` to prevent icon flashing.

## v1.3.2-linux.2

### Added
- Dynamic Blish HUD corner icon offset using Nexus shared memory.

## v1.3.2-linux.1

### Added
- Integrated Raidcore Nexus DX11 overlay addon (`blish_hud_nexus.dll`) with built-in Blish HUD runner and zip packaging.
- Automated GitHub Release workflow for the Linux / Nexus fork.
