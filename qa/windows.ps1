# Requires an interactive Windows desktop. Real screen frames stay on localhost.
# Build against a disposable copy so the test relay never enters release binaries.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$source = Join-Path $root 'src-tauri'
$target = Join-Path $source 'target'
$project = Join-Path $target 'qa-windows'
if (Test-Path -LiteralPath $project) {
    $project = Join-Path $target ("qa-windows-" + [Guid]::NewGuid().ToString('N'))
}
New-Item -ItemType Directory -Path $project | Out-Null
foreach ($name in 'src','build.rs','Cargo.toml','Cargo.lock','capabilities','icons','tauri.conf.json','Info.plist') {
    Copy-Item -LiteralPath (Join-Path $source $name) -Destination $project -Recurse
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'relay_qa.rs') -Destination (Join-Path $project 'src/transport/')
Add-Content -LiteralPath (Join-Path $project 'src/transport.rs') -Value '#[cfg(test)] mod relay_qa;' -Encoding utf8
$manifest = Join-Path $project 'Cargo.toml'
cargo test --manifest-path $manifest --target-dir $target --locked --release --lib relay_qa -- --ignored --nocapture --test-threads=1
if ($LASTEXITCODE) { throw 'Windows streaming checks failed' }
