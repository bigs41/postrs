# Development

## Requirements

- Rust 1.75+ (edition 2021)
- **Windows:** Visual Studio Build Tools with C++ workload (`link.exe`) or MinGW (`dlltool.exe`) matching your Rust host target
- **Linux/macOS:** standard `gcc` / `clang`

## Build

### Windows + `x86_64-pc-windows-gnu` (current default for many setups)

Rust ships a bundled MinGW, but **`dlltool.exe` must be on PATH**. In PowerShell from the repo root:

```powershell
. .\scripts\gnu-env.ps1
cargo run -p postrs-app
```

Or one line:

```powershell
. .\scripts\gnu-env.ps1; cargo build --release
```

### Windows + `x86_64-pc-windows-msvc`

Install [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++** and the **Windows SDK**, then:

```powershell
rustup default stable-x86_64-pc-windows-msvc
. .\scripts\msvc-env.ps1
cargo run -p postrs-app
```

#### `ring` / LNK1181 (`sha256-x86_64-nasm.o`)

`jsonwebtoken` depends on `ring`. If the error mentions a missing file under `ring-0.17.14\pregenerated\*.o`, antivirus may have quarantined it:

```powershell
. .\scripts\msvc-env.ps1
. .\scripts\repair-ring-cache.ps1
cargo clean
cargo run -p postrs-app
```

HTTPS uses **native-tls** (not `rustls`), but `ring` is still required for JWT.

### All platforms

```sh
cargo build --release
cargo build --release -p postrs-app
cargo build --release -p postrs-cli
```

## Design references

HTML wireframes live in `design/` (EchoAPI-style APIs view, load test runner, workspace settings).