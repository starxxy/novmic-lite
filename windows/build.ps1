#requires -Version 7.0
# Copyright © 2026 9hao.maker. See LICENSE.txt.
param([string]$Apk="$PSScriptRoot\..\mobile\build\app\outputs\flutter-apk\app-release.apk")
$ErrorActionPreference = 'Stop'
$apkPath = (Resolve-Path -LiteralPath $Apk).Path
$signer = apksigner verify --print-certs $apkPath
if ($LASTEXITCODE -or $signer -notcontains 'Signer #1 certificate SHA-256 digest: f832788a81b01c376b939b090be610cae2814e0eb861083abb015531c921770a') {throw 'Expected original novmic Lite signing certificate'}
$manifest = aapt2 dump badging $apkPath
if ($LASTEXITCODE -or !($manifest -match "^package: name='com.novamic.lite' versionCode='30004' versionName='3.0.4'") -or $manifest -notcontains "native-code: 'arm64-v8a' 'x86_64'") {throw 'Unexpected Android build'}
Push-Location $PSScriptRoot
try {
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Rust build failed' }
    $metadata = cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-msvc | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Dependency inventory failed' }
    $notices = [Text.StringBuilder]::new()
    foreach ($package in ($metadata.packages | Where-Object source | Sort-Object name,version)) {
        $folder = Split-Path $package.manifest_path
        $licenses = @(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -Match '^(LICENSE|NOTICE|COPYING|COPYRIGHT)' | Sort-Object Name)
        if (!$licenses.Count -or !$package.license) { throw "Missing notice for $($package.name)" }
        [void]$notices.AppendLine("==== $($package.name) $($package.version) | $($package.license) ====")
        [void]$notices.AppendLine("https://crates.io/crates/$($package.name)/$($package.version)")
        foreach ($license in $licenses) {
            [void]$notices.AppendLine($license.Name)
            [void]$notices.AppendLine([IO.File]::ReadAllText($license.FullName))
        }
    }
    [void]$notices.AppendLine([IO.File]::ReadAllText((Resolve-Path '..\tools\InnoSetup-LICENSE.txt')))
    $out = 'target\NovmicLite'
    New-Item -ItemType Directory -Force $out | Out-Null
    $names = @('NovmicLite.exe','LICENSE.txt','README.md','THIRD-PARTY.txt','novmic-Lite-android-v3.0.4.apk')
    foreach ($item in Get-ChildItem $out -Force) {
        if ($item.Name -notin $names -or $item.PSIsContainer -or $item.LinkType) { throw 'Unexpected staging entry' }
    }
    $notices.ToString() | Set-Content "$out\THIRD-PARTY.txt" -Encoding utf8
    Copy-Item ..\LICENSE.txt, ..\README.md, target\release\NovmicLite.exe $out
    Copy-Item -LiteralPath $apkPath -Destination "$out\novmic-Lite-android-v3.0.4.apk"
    if ((Get-FileHash "$out\LICENSE.txt").Hash -ne (Get-FileHash '..\mobile\assets\LICENSE.txt').Hash) {throw 'License mismatch'}
    Get-Content ..\LICENSE.txt -Encoding utf8 -Raw | Set-Content target\LicenseSetup.txt -Encoding utf8BOM
    Get-Content Lite.iss -Encoding utf8 -Raw | Set-Content target\setup.iss -Encoding utf8BOM
    $compiler = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
    if (!(Test-Path $compiler)) { $compiler = (Get-Command ISCC.exe).Source }
    & $compiler /Q "/DProjectRoot=$PSScriptRoot" target\setup.iss
    if ($LASTEXITCODE) { throw 'Installer build failed' }
    Compress-Archive -Path $out -DestinationPath 'target\novmic-Lite-windows-x64-v3.0.4.zip' -Force
} finally { Pop-Location }

