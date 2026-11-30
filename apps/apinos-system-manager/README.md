# ApinOS System Manager

Professional GTK4 desktop system dashboard for ApinOS 2.0.

## Current implementation

- Professional navigation shell and dashboard.
- Read-only system overview: OS, kernel, uptime, CPU model/core count, RAM, and root filesystem usage.
- Live CPU and memory refresh.
- Module navigation with explicit "not enabled yet" states for features that are not implemented.

The first milestone intentionally avoids privileged operations. Service control, package management, firewall changes, storage mutations, and other administrative actions must not be exposed until their authorization and safety design is implemented and tested.

## Build requirements

Debian 13 build environment:

```sh
sudo apt install cargo rustc pkg-config libgtk-4-dev
cargo build --release
```

Runtime dependency: `libgtk-4-1`.

## Run

```sh
cargo run --release
```

License: GPL-3.0-or-later.
