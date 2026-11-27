$ErrorActionPreference = 'Stop'

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Push-Location $repoRoot
try {
    if (-not (Get-Command wasm-bindgen -ErrorAction SilentlyContinue)) {
        throw 'wasm-bindgen CLI not found. Install it with: cargo install wasm-bindgen-cli --version 0.2.130 --locked'
    }

    cargo build -p demo --target wasm32-unknown-unknown
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }

    wasm-bindgen target/wasm32-unknown-unknown/debug/demo.wasm --out-dir demo/web/pkg --target web
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
}
finally {
    Pop-Location
}