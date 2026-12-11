#requires -Version 7.4
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    New-Item -Force -ItemType Directory -Path dist | Out-Null
    cargo test --offline
    foreach($arch in 'aarch64','x86_64'){
        $name = if($arch -eq 'aarch64'){'arm64'}else{'x64'}
        rustc --edition 2021 --crate-name strata_sphere --target "$arch-pc-windows-msvc" -C opt-level=3 -C strip=symbols --remap-path-prefix "$root=Strata-Sphere" src/main.rs -o "dist/Strata-Sphere-windows-$name.exe"
        rustc --edition 2021 --crate-name strata_sphere --target "$arch-unknown-linux-musl" -C linker=rust-lld -C target-feature=+crt-static -C opt-level=3 -C strip=symbols --remap-path-prefix "$root=Strata-Sphere" src/main.rs -o "dist/Strata-Sphere-linux-$name"
    }
} finally {Pop-Location}
