# Modern TIX

A modern Windows 10/11 take on the TIX LED clock. The original TIX was made by Cube Root Labs; this is an
independent homage and isn't affiliated with them.

> **Made with AI:** Modern TIX was created by Ben Somner using Claude Code, Anthropic's AI coding assistant.
> The code, icon and documentation were written by the AI from Ben's design ideas and feedback, then tested
> and refined together.

![Modern TIX showing 12:47 in the Classic TIX colours](docs/screenshots/clock-dark.png)

## How to read it

Count the lit squares in each block to read the time:

| Block | Squares | Shows |
|---|---|---|
| 1 | 3 | Hour tens |
| 2 | 9 | Hour units |
| 3 | 6 | Minute tens |
| 4 | 9 | Minute units |

The clock above shows 12:47: 1, 2, 4 and 7 lit squares. The pattern reshuffles every 1 s, 4 s (default) or 60 s,
but the count only changes with the time.

## Download

Get `ModernTIX-<version>-win-x64.zip` from the [Releases page](../../releases/latest). It's about 5 MB, and there's
nothing else to install.

Extract the zip anywhere and run `ModernTIX.exe`. Windows may show a SmartScreen warning because the app isn't
code-signed; choose **More info → Run anyway**.

**Updating from version 1:** exit the old clock from its tray icon first, then run the new one. It keeps your
settings. If you use "Start with Windows", that moves to the new one too.

## Screenshots

| Light theme | Round LEDs, no background, Ocean colours | Warm night colours, 60% background |
|---|---|---|
| ![Light theme](docs/screenshots/clock-light.png) | ![Round LEDs floating on the desktop in the Ocean colours](docs/screenshots/clock-floating.png) | ![Warm night colours with a part-transparent background](docs/screenshots/clock-warm.png) |

| Settings: Display | Settings: Appearance |
|---|---|
| ![Settings window, Display tab](docs/screenshots/settings-display.png) | ![Settings window, Appearance tab](docs/screenshots/settings-appearance.png) |

## Using it

- **Move:** drag the clock. **Resize:** Ctrl + scroll over it.
- **Quick options:** right-click the clock (24-hour, pattern speed, rotation, always on top, lock position,
  Settings, About).
- **Rotate:** normal, 90° clockwise, 180° or 90° anticlockwise. The clock turns around its centre and stays on screen.
- **Tray icon:** left-click shows or hides the clock; right-click for click-through, Settings and Exit.
- **Settings** (tabs for Clock, Display, Appearance, Night, Behaviour and About): colours per block and for unlit
  squares, colour presets, brightness, LED glow strength (0–100%), square or round LEDs, smooth fades between
  patterns, size, theme (Match Windows / Light / Dark), background (Solid, or Acrylic / Mica on Windows 11 22H2+),
  background opacity (0% leaves just the LEDs floating), hover tooltip (with or without the date), start with
  Windows.
- **Night dimming:** a lower brightness between two times, e.g. 22:00 to 07:00.
- **Click-through:** the mouse passes through the clock to whatever is underneath. It's only in settings and the
  tray menu, never the clock's own menu, so it can always be turned off again.
- **Full-screen apps:** the clock hides while a full-screen game, video or presentation is on its monitor.

Acrylic and Mica need Windows' transparency effects, which aren't available in remote sessions and some virtual
machines. The clock uses its solid background when they're off, and while click-through is on.

### Where settings are kept

Settings are stored in `%APPDATA%\ModernTIX\settings.json`. "Start with Windows" adds a `Modern TIX` entry under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

**Portable mode:** if `ModernTIX.settings.json` exists next to `ModernTIX.exe`, the app uses that instead, so the
folder can be copied to a USB stick or synced between PCs. Turn it on or off in Settings → Behaviour, which moves the
settings file for you. The folder has to be writable (not Program Files). "Start with Windows" still uses the
registry on each PC.

## What's new in version 2

Version 2 is rebuilt from the ground up in Rust. It looks and works the same, but it's much lighter:

| | Version 1 (.NET) | Version 2 (Rust) |
|---|---|---|
| Download | 67 MB, or 0.1 MB plus .NET 10 | About 5 MB |
| Memory | 80 MB | 3 MB, plus about 10 MB while settings is open |
| Opens in | About 1 second | Under 0.1 seconds |
| CPU | 0.6% of one core | 0.06% |

Measured on Windows 10 with the default settings. The version 1 source is still available
[here](../../tree/7b25b0e).

## Building

Needs [Rust](https://rustup.rs), and Visual Studio or its Build Tools with the "Desktop development with C++"
workload.

```
cargo test
cargo build --release
```

The finished exe is `target\cargo\release\ModernTIX.exe`. The release build takes a few minutes the first time.

To check how Acrylic and Mica are drawn on a version of Windows without them, set `MODERN_TIX_FORCE_BACKDROP=1` and
run a debug build. There's nothing behind the squares, but the rest is the same.

## Planned features

- Multiple clocks for different time zones, each with an optional short time zone label (e.g. UTC, EST, JST).

## Credits

The settings window is made with [Slint](https://slint.dev), used under its Royalty-free licence. The other
open-source packages are listed in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
