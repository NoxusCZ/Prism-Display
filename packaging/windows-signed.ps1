param(
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{40}$')][string]$Thumbprint,
    [Parameter(Mandatory)][uri]$TimestampUrl
)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
        Where-Object { $_.Thumbprint -eq $Thumbprint -and $_.HasPrivateKey }
    if (!$cert -or !$cert.Verify()) { throw 'A trusted, current code-signing certificate with a private key is required.' }
    $config = Join-Path $PWD 'src-tauri/target/windows-sign.json'
    New-Item -ItemType Directory -Force -Path src-tauri/target | Out-Null
    @{bundle=@{windows=@{
        certificateThumbprint=$Thumbprint
        digestAlgorithm='sha256'
        timestampUrl=$TimestampUrl.AbsoluteUri
        tsp=$true
    }}} | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $config -Encoding ascii
    npm.cmd run release -- --bundles nsis --config $config
    if ($LASTEXITCODE) {throw 'Signing build failed'}
    $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
    $installer = "src-tauri/target/release/bundle/nsis/PrismDisplay_${version}_x64-setup.exe"
    $sig = Get-AuthenticodeSignature -LiteralPath $installer
    if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Thumbprint -ne $Thumbprint -or !$sig.TimeStamperCertificate) {
        throw 'Installer did not pass publisher and timestamp verification.'
    }
    Write-Output "Verified $installer"
} finally {
    Pop-Location
}
