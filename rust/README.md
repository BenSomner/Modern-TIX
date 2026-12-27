# Modern TIX in Rust (in progress)

A rebuild of Modern TIX in Rust, to make it one small exe with nothing to install. It shares its settings file with
the .NET app, so people can move between the two. Only one of them runs at a time.

**Works:** everything the .NET app does, including the settings window. That runs as a separate copy of the app, so
the memory it needs is only used while it's open.

**Not tested yet:** how Acrylic and Mica look on Windows 11, and screens scaled above 100%.

## Measurements

Release build against the .NET 10 app, both at 100% size with the same settings, on Windows 10 (4.2 GHz CPU).

| | .NET 10 | Rust |
|---|---|---|
| Memory (as in Task Manager) | 79.5 MB | 3.0 MB, plus about 10 MB while settings is open |
| CPU, default settings | 0.62% of one core | 0.06% |
| CPU, fading every second | 10.1% of one core | 4.5% |
| Launch to visible | 1,030 ms | 64 ms |
| Exe | 72 MB standalone, or 0.4 MB plus the .NET runtime | 9.2 MB |
| Download | 67 MB standalone, or 0.1 MB plus the .NET runtime | 5.2 MB |

## Building

Needs Rust, plus the Windows SDK and C++ build tools that come with Visual Studio. Run Cargo from this folder, so it
picks up `.cargo/config.toml`, which builds the C runtime into the exe:

```
cargo test
cargo build --release
```

The release build takes a few minutes, as it squeezes Slint down as far as it can.

If linking fails with `cannot open file 'libcmt.lib'`, the Visual Studio that Rust found doesn't have the desktop C++
libraries. Either add the "Desktop development with C++" workload, or build from the "x64 Native Tools Command
Prompt" of a version that does.

To check the Acrylic/Mica window on a version of Windows without them, set `MODERN_TIX_FORCE_BACKDROP=1` and run a
debug build. It draws the same way, but with nothing behind the squares.

## Credits

The Rust version's settings window is made with [Slint](https://slint.dev), used under its Royalty-free licence.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
