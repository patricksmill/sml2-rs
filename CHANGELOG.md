# Changelog

All notable changes to Six Golden Coins will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [v0.4.1] - 2026-11-30

SML2DX through RecompLauncher, the full settings list in the launcher, SDL3 controller support, and Windows fullscreen and Switch Pro Controller fixes.

### Added
- RecompLauncher can take SML2DX v1.8.1 as an optional second input (the IPS
  patch, the patched ROM, or a zip of either). The game installs it at launch
  and turns DX Mode on the first time, and rebuilds the DX graphics from it
  after updates without asking for the file again.
- The DX import accepts a `.zip` holding exactly one DX ROM or `.ips` patch.
- RecompLauncher's game settings follow the in-game Settings menu: status bar,
  palette filter, widescreen, camera zoom, integer scaling, volume levels,
  mute, stick dead zone, DX Mode and character join fullscreen, motion
  smoothing and expanded levels.

### Changed
- Controllers are read through SDL3 on every platform, with the Xbox,
  PlayStation and Switch layouts and Steam Input's virtual controllers. The
  chosen controller carries over from earlier settings.

### Fixed
- The Switch Pro Controller's buttons work on Windows.
- On Windows, starting in fullscreen fills the screen instead of opening a
  borderless window at the windowed size.

## [v0.4.0] - 2026-11-30

Pumpkin Zone map and boss scenery, RecompLauncher support with achievements, a connected Mario Zone 1, and a Wayland fullscreen fix.

### Added
- RecompLauncher support: run from the launcher, the game keeps its settings,
  saves and imported ROM files in the launcher's data folder, accepts a ROM
  passed by the launcher, and leaves updates to the launcher. Every release
  ships `recomplauncher.json`.
- Recomp Achievements: run from RecompLauncher, the game reports 28
  achievement conditions to the launcher, which shows the unlocks and keeps
  them. Debug tools and frame stepping mark the session Casual. Without the
  launcher, nothing is tracked.
- ROM import accepts a `.zip` holding exactly one `.gb` or `.gbc` ROM.
- Scenery around the Pumpkin Zone map and boss arena in widescreen and
  zoomed-out views.
- Expanded Mario Zone 1 joins the shaft's side pipe to the bottom room in one
  connected layout, with scenery for the rebuilt map.

### Changed
- Scenery Editor lists levels by zone and number (such as Macro Zone secret)
  instead of their tileset name, which misnamed secret levels that borrow
  another zone's graphics.
- Settings is a wider two-pane dialog: the right pane explains the hovered or
  selected setting, with live previews for the status bar, widescreen, camera
  zoom, palette filter and integer scaling.

### Fixed
- Map transition flashes now cover the full widescreen or zoomed-out view,
  including the black surround, in both original and DX colors.
- On Linux/Wayland, starting in fullscreen no longer freezes the picture
  while audio continues, and no longer runs out of memory
  ([#1](https://github.com/patricksmill/sml2-rs/issues/1)).
- The boss-clear jingle plays once, when the coin reaches the castle, instead
  of also playing while the reward rises.
- Ground-walking enemies reset every sprite flip bit when they appear, as in
  the original, instead of changing only which way they face.

## [v0.3.1] - 2026-11-13

Safer saves, simpler ROM import, and Pumpkin Zone 2 camera fixes.

### Fixed
- In widescreen and zoomed-out views, rebuilt levels (Expanded levels on)
  stop the camera at their goal, like the original, instead of scrolling
  past it; Pumpkin Zone 2 showed the empty screens beyond its goal.
- In the rebuilt Pumpkin Zone 2, jumping no longer leaves the camera lower
  than it started, showing the rock below the floor.
- A save file that exists but can't be read, has the wrong size, or can't be
  resumed is no longer replaced by a blank save on the next save. The game
  explains the problem and saves nothing until the file is fixed or removed.

### Changed
- Importing the original ROM verifies it and reuses a matching install
  instead of extracting and replacing it again. Only a missing, outdated or
  broken install is rebuilt. A DX install made for older base files is no
  longer deleted; it is set aside until the DX ROM is imported again.

## [v0.3.0] - 2026-11-12

Extended scenery, a connected Pumpkin Zone 2, smoother room transitions, and in-game updates.

### Added
- Extended scenery for the introductory level and Pumpkin Zone 1–4.
- Macro Zone 1–4 scenery, including its map and boss arena, verified in-game
  by the maintainer.
- Expanded Pumpkin Zone 2 joins its secret-pipe room and cave into one
  connected layout, with separate scenery for the rebuilt map.
- In-game update checks and verified downloads, plus Help and About menus.
- Packaged Linux AppImage, Windows zip, and macOS app downloads with SHA-256
  checksums.

### Fixed
- Enlarged views blend across unlocked vertical room transitions, including
  Macro Zone pipe descents.
- Scenery Editor previews regional DX palettes correctly.
- Walking out of Wario's Castle door with fewer than six coins no longer
  sends Mario straight back inside.
- Mario is no longer cut off at the bottom while walking up to Wario's Castle
  door in widescreen and zoomed-out views.

### Known issues
- On some Linux/Wayland systems, fullscreen freezes rendering while audio
  continues ([#1](https://github.com/patricksmill/sml2-rs/issues/1)).
  This does not block this release. Run through XWayland as a workaround:
  `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET ./AppRun` from an extracted
  AppImage, or apply the same environment to the game executable.

## [v0.2.1] - 2026-11-02

### Added
- The top toolbar can be toggled with a controller binding from Settings →
  Controls.

### Fixed
- macOS now uses native GameController input, fixing Bluetooth controller
  detection and input after reconnecting.


## [v0.2.0] - 2026-11-01

### Added
- Expanded levels (Settings → Mods → Levels, on by default): Tree Zone 2 is
  rebuilt as one connected map. Its pipe no longer teleports Mario between
  sections, and the camera scrolls freely to the level's edges. Turn the
  setting off to play the original layout.
- Tree Zone 3's camera scrolls freely through its pipes instead of sliding
  between rooms (with Expanded levels on).
- Scenery for Tree Zones 1, 2 (rebuilt), 3, 4 and 5, the zone's bonus level
  and the Tree Zone map in widescreen and zoomed-out views.
- Cloud scenery around the Tree Zone boss arena in widescreen and zoomed-out
  views, also available in the Scenery Editor.
- Scenery Editor: rebuilt levels open as their rebuilt map with their own
  scenery file, and a Select tool copies an area to stamp it repeatedly.
- Spin jump button: ZL / ZR on a controller (C on the keyboard) spins Mario
  while he is in the air, without holding Down. Rebind it in Settings →
  Controls; existing settings files pick up the new default.

### Changed
- With the Modern status bar, the overworld hub's lives and coins appear in
  the top-left corner instead of the bottom-right strip.

### Fixed
- Modern HUD counters let arena scenery show through their gaps instead of
  leaving white rectangles. Glyphs and outlines remain visible in native and
  DX rendering, and native pause flashes keep the HUD background transparent.
- Tree Zone 3's outdoor entrance keeps its original DX colors when the hive's
  palette loads while the entrance is still visible in widescreen or zoomed-out
  views.
- Boss arenas no longer draw the preceding level's scenery with the arena's
  DX tiles and palettes. Arena scenery follows the camera's picture instead
  of the center of the window.
- Modern status bar counters render correctly in levels whose palettes use
  different colors for the original status strip's background and numbers.
- Scenery Editor: boss arenas show the screen the fight is played on, not the
  part of the arena layout beside it.
- In widescreen and zoomed-out views, the camera pans smoothly between rooms
  instead of jumping at the start and end of each screen transition.
- In widescreen and zoomed-out views, the camera no longer races past the end
  of an autoscroll level when Mario walks left of the screen's middle.
- In widescreen and zoomed-out views, distant objects no longer trigger
  proximity behavior too early, including Pumpkin Zone spikes and the
  hippo level's waiting bobbers.
- In widescreen and zoomed-out views, defeated enemies, respawning enemies
  and Wario's Castle mines use the visible area's edges, preventing enemies
  from disappearing or respawning while still in view.
- In zoomed-out views, Mario's death animation follows a continuous arc and
  fades after he falls below the visible area.

## [v0.1.1] - 2026-10-27

### Fixed
- macOS plays sound through CoreAudio; it no longer needs PulseAudio.

## [v0.1.0] - 2026-10-27

First release. Each download is a single executable; bring your own
**Super Mario Land 2 UE v1.0** ROM and import it from **Settings → Game**.

### Added
- Native Rust port of Super Mario Land 2: 6 Golden Coins with a fixed 60 Hz
  simulation, for Windows x64, Linux x86_64 and macOS Apple Silicon.
- In-app ROM verification and import; no extracted files are needed.
- Widescreen (16:9, 21:9 or window size), camera zoom-out up to 200%, and
  motion smoothing for displays faster than 60 Hz.
- Game Boy, Pocket, Game Boy Color, Super Game Boy and Amber display palettes,
  plus an optional Modern status bar.
- SML2DX v1.8.1 support from your own ROM or IPS patch: DX graphics, palettes,
  level layouts and Luigi's movement, playing as Mario or Luigi.
- Keyboard and controller rebinding, controller hotplug, fullscreen and saved
  settings.

### Known limitations
- Not emulator-exact. Widescreen and camera zoom activate enemies earlier,
  which changes some encounters; use Widescreen Off and 100% zoom for the
  original behavior.
- macOS plays sound only if PulseAudio's `pacat` is installed. Builds are
  unsigned.
- DX palette uploads don't yet follow the original's VBlank job order.
