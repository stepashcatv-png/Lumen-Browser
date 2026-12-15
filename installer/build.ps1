# Run from the repository root in PowerShell 7 with Inno Setup 6 installed.
param([string]$Iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe", [switch]$TestInstall)
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath $Iscc)) { throw "Inno Setup compiler not found: $Iscc" }
$out = Join-Path (Get-Location) 'target\setup'
New-Item -ItemType Directory -Force $out | Out-Null
$previous = $env:RUSTFLAGS
$target = 'x86_64-pc-windows-msvc'
try {
    $env:RUSTFLAGS = '-C target-feature=+crt-static'
    cargo build --locked --release --target $target
    if ($LASTEXITCODE) { throw 'Browser build failed' }
} finally {
    $env:RUSTFLAGS = $previous
}
$release = "target\$target\release"
Copy-Item "$release\lumen.exe" "$out\Lumen-Browser.exe"
$icon = Get-ChildItem "$release\build" -Recurse -Filter lumen.ico | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
Copy-Item -LiteralPath $icon.FullName -Destination "$out\Lumen.ico"
$bootstrap = "$out\MicrosoftEdgeWebview2Setup.exe"
Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $bootstrap
$sig = Get-AuthenticodeSignature -FilePath $bootstrap
if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notmatch '^CN=Microsoft Corporation,') {
    throw 'WebView2 bootstrapper signature verification failed'
}
$options = @('/Q')
if ($TestInstall) { $options += '/DTestInstall' }
& $Iscc @options installer\lumen.iss
if ($LASTEXITCODE) { throw 'Installer build failed' }
