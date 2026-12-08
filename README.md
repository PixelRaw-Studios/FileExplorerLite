# File Explorer Lite (Native Rust)

A lightweight native Rust file manager and PC repair toolkit for Windows. The project is designed with low-resource computers in mind, including systems with limited RAM and traditional HDD storage.

> **Project status:** This repository is being prepared for public development and community bug reports. Compatibility statements and performance goals should be independently verified on the target Windows versions and hardware before being treated as guarantees.

## Overview

File Explorer Lite is built with Rust and the `egui` / `eframe` GUI stack. The existing project documentation describes the following capabilities:

- Multi-tab file browsing (up to 8 tabs).
- Details, icon grid, list, and tiles views.
- Built-in text/code viewer for supported text files.
- Themes, theme customization, and icon color options.
- File extension badges and file-type icons.
- Recycle Bin metadata parsing.
- File operations and background directory/search work.
- A collection of repair and utility tasks, including a largest-files finder.

Images, videos, audio, and PDF files are intended to open in the operating system's default application rather than being rendered by an embedded viewer.

Feature behavior may vary by platform and build configuration. Please report reproducible issues with steps and environment details.

## Screenshots

Screenshots will be added here as the project UI is documented and tested.

## Requirements

- Rust toolchain (stable recommended).
- Windows for the primary desktop application.
- A C compiler and Windows resource tools may be needed for some MinGW builds.
- See the build notes below for the Windows GNU and MSVC distinction.

Install Rust using [rustup](https://rustup.rs/).

## Build from source

### Windows (recommended)

1. Install Rust with rustup.
2. Open Command Prompt or PowerShell in the repository directory.
3. Run:

```powershell
cargo build --release
```

The executable is normally produced at:

```text
target\release\file_explorer_lite.exe
```

You can also run `build.bat`. It prefers the `x86_64-pc-windows-gnu` target when that target is installed; otherwise it uses the default toolchain target.

### Windows 7 compatibility note

The repository contains a Windows GNU compatibility shim (`win7_shim.c`) and build logic in `build.rs`. The build script attempts to compile and link that shim for the `x86_64-pc-windows-gnu` target when the required compiler and archiver are available.

The build script itself warns that the default MSVC build targets Windows 10+ unless additional compatibility support is linked. **Windows 7 compatibility has not been independently certified by this repository setup guide.** Please test the actual release binary on each claimed Windows version before advertising support.

### Linux checks

The application is Windows-focused, but some Rust checks can be run on Linux:

```bash
cargo fmt --all -- --check
cargo check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

A successful Linux check does not prove that Windows-specific functionality works.

## Repository layout

```text
.
├── .cargo/                 # Cargo target configuration
├── .github/                # GitHub templates and CI
├── assets/                 # Application icons
├── src/
│   ├── ui/                 # UI modules
│   ├── app.rs               # Application logic
│   ├── fs_ops.rs            # Filesystem operations
│   ├── repair.rs            # Repair and utility functionality
│   ├── settings_io.rs       # Settings persistence
│   └── main.rs              # Application entry point
├── build.bat
├── build.rs
├── Cargo.toml
├── Cargo.lock
└── README.md
```

## Reporting bugs

Before opening an issue:

1. Search existing [issues](../../issues) for duplicates.
2. Use the **Bug report** template.
3. Include exact reproduction steps and expected versus actual behavior.
4. Include Windows version, application version, Rust/build target if relevant, and logs or screenshots with private information removed.
5. Do not attach personal files or sensitive system information.

For suspected security vulnerabilities, **do not open a public issue**. Follow [SECURITY.md](SECURITY.md).

## Contributing

Contributions such as bug reports, reproducible test cases, documentation improvements, and focused pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before submitting changes.

## Security

Please read [SECURITY.md](SECURITY.md) for responsible vulnerability reporting.

## License

No license has been added to this repository yet. Until the project owner selects and adds a license, all rights remain with the respective copyright holder(s). **Do not assume that the code is open source or that reuse, modification, or redistribution is permitted.**

## Project version

The supplied source archive is named `v3.5.10`, while `Cargo.toml` currently declares package version `2.1.0`. These identifiers have not been reconciled. Confirm the intended release version before creating a GitHub release or publishing binaries.
