# Modern TIX in Rust (prototype)

The clock on its own, rebuilt in Rust to see how much lighter it could be than the .NET app. It reads the same
settings file but never writes to it, so it can't affect the real app.

**Works:** the clock with every colour, shape, glow, size, rotation, theme, opacity, fade and night dimming setting;
dragging; Ctrl + scroll to resize; and a basic right-click menu.

**Not done yet:** the settings window, tray icon, hover tooltip, click-through, hiding for full-screen apps,
Acrylic/Mica, start with Windows, saving settings, and keeping to a single copy.

## Measurements

Release build against the .NET 10 app, both at 100% size with the same settings, on Windows 10 (4.2 GHz CPU).

| | .NET 10 | Rust |
|---|---|---|
| Memory (as in Task Manager) | 79.5 MB | 2.6 MB |
| CPU, default settings | 0.62% of one core | 0.05% |
| CPU, fading every second | 10.1% of one core | 3.7% |
| Launch to visible | 1,030 ms | 26 ms |
| Exe | 72 MB standalone, or 0.4 MB plus the .NET runtime | 0.3 MB |

The missing features will add to the Rust figures, the settings window most of all.

## Building

Run Cargo from this folder, so it picks up `.cargo/config.toml`, which builds the C runtime into the exe:

```
cargo test
cargo build --release
```

If linking fails with `cannot open file 'libcmt.lib'`, the Visual Studio that Rust found doesn't have the desktop C++
libraries. Either add the "Desktop development with C++" workload, or build from the "x64 Native Tools Command
Prompt" of a version that does.
