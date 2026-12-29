# Builds the per-machine Windows MSI from compiled binaries.
# All product and service names come from softlock-service.exe --print-names.
param(
    [Parameter(Mandatory = $true)]
    [string]$BinDir,
    [Parameter(Mandatory = $true)]
    [string]$OutPath,
    [string]$Version = "0.1.9.0"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$BinDir = (Resolve-Path $BinDir).Path
$serviceExe = Join-Path $BinDir "softlock-service.exe"
foreach ($name in @("softlock-service.exe", "softlock-lockhost.exe", "softlock-broker.exe", "softlock-app.exe")) {
    $path = Join-Path $BinDir $name
    if (-not (Test-Path $path)) {
        throw "missing binary: $path"
    }
}

$lines = & $serviceExe --print-names
if ($LASTEXITCODE -ne 0) {
    throw "softlock-service.exe --print-names failed with exit code $LASTEXITCODE"
}
$product = ($lines | Where-Object { $_ -like "product=*" }) -replace "^product=", ""
$serviceName = ($lines | Where-Object { $_ -like "name=*" }) -replace "^name=", ""
$serviceDisplay = ($lines | Where-Object { $_ -like "display=*" }) -replace "^display=", ""
if (-not $product -or -not $serviceName -or -not $serviceDisplay) {
    throw "softlock-service.exe --print-names did not report product, name, and display"
}

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$wxsPath = Join-Path $scriptDir "product.wxs"
$rtfPath = Join-Path $scriptDir "service-transparency.rtf"
if (-not (Test-Path $rtfPath)) {
    throw "missing transparency RTF: $rtfPath"
}
$iconPath = (Resolve-Path (Join-Path $scriptDir "..\..\crates\softlock-app\src-tauri\icons\icon.ico")).Path

$generatedRtf = ((& $serviceExe --print-transparency-rtf) -join "`n") + "`n"
if ($LASTEXITCODE -ne 0) {
    throw "softlock-service.exe --print-transparency-rtf failed with exit code $LASTEXITCODE"
}
$diskRtf = (Get-Content -Raw -Path $rtfPath) -replace "`r`n", "`n"
if ($diskRtf -ne $generatedRtf) {
    throw "service-transparency.rtf does not match softlock-service.exe --print-transparency-rtf"
}

$outDir = Split-Path -Parent $OutPath
if ($outDir -and -not (Test-Path $outDir)) {
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
}

& wix build $wxsPath `
    -arch x64 `
    -ext WixToolset.UI.wixext `
    -ext WixToolset.Util.wixext `
    -d "ProductDisplayName=$product" `
    -d "ServiceName=$serviceName" `
    -d "ServiceDisplayName=$serviceDisplay" `
    -d "ProductVersion=$Version" `
    -d "BinDir=$BinDir" `
    -d "TransparencyRtf=$rtfPath" `
    -d "AppIconPath=$iconPath" `
    -o $OutPath

if ($LASTEXITCODE -ne 0) {
    throw "wix build failed with exit code $LASTEXITCODE"
}
Write-Output "built MSI: $OutPath"
