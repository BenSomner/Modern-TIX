# Modern TIX in Rust (in progress)

A rebuild of Modern TIX in Rust, to make it one small exe with nothing to install. It shares its settings file with
the .NET app, so people can move between the two. Only one of them runs at a time.

**Works:** everything about the clock itself, saving settings (including portable mode), the tray icon, right-click
menus in light and dark, the hover tooltip, click-through, hiding for full-screen apps, and Acrylic/Mica.

**Not done yet:** the settings window, and the two switches that live in it: start with Windows, and turning portable
mode on and off.

**Not tested yet:** Windows 11, including how Acrylic and Mica look, and screens scaled above 100%.

## Measurements

Release build against the .NET 10 app, both at 100% size with the same settings, on Windows 10 (4.2 GHz CPU).

| | .NET 10 | Rust |
|---|---|---|
| Memory (as in Task Manager) | 79.5 MB | 2.8 MB |
| CPU, default settings | 0.62% of one core | 0.06% |
| CPU, fading every second | 10.1% of one core | 4.1% |
| Launch to visible | 1,030 ms | 63 ms |
| Exe | 72 MB standalone, or 0.4 MB plus the .NET runtime | 0.4 MB |

## Building

Needs Rust, plus the Windows SDK and C++ build tools that come with Visual Studio. Run Cargo from this folder, so it
picks up `.cargo/config.toml`, which builds the C runtime into the exe:

```
cargo test
cargo build --release
```

If linking fails with `cannot open file 'libcmt.lib'`, the Visual Studio that Rust found doesn't have the desktop C++
libraries. Either add the "Desktop development with C++" workload, or build from the "x64 Native Tools Command
Prompt" of a version that does.

To check the Acrylic/Mica window on a version of Windows without them, set `MODERN_TIX_FORCE_BACKDROP=1` and run a
debug build. It draws the same way, but with nothing behind the squares.
