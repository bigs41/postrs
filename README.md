# PulseBench (postrs)

Native Rust API client with load testing, built on `iced` and `rustman-engine`.

## Build

```sh
cargo build --release
cargo run -p postrs-app
cargo run -p postrs-cli -- --help
```

Requires Rust 1.75+ and a working linker for `rusqlite` bundled SQLite.

On Windows with the `msvc` toolchain, install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload so `link.exe` is available.

Design wireframes: `design/`. Architecture and crate map: see plan todos in the repo.