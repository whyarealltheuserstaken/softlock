param([string]$Out,[string]$Tools)
$ErrorActionPreference="Stop"
if(Test-Path $Out){throw "Use a new destination"}
$sha=git rev-parse HEAD
if($sha -ne "91239ab2ecfce1f2758995e0e15c71489c18e907"){throw "wrong source"}
if((git status --porcelain --untracked-files=no)){throw "Tracked changes"}
New-Item -ItemType Directory "$Out/bin"|Out-Null
$Out=(Resolve-Path $Out).Path
$bin="$Out/bin"
$wix="$Tools/wix/tools/net6.0/any/wix.dll"
$map=@{AppExe="softlock-app";ServiceExe="softlock-service";BrokerExe="softlock-broker";LockHostExe="softlock-lockhost"}
foreach($name in $map.Values){
 Copy-Item "$env:CARGO_TARGET_DIR/release/$name.exe" $bin
 $bytes=[IO.File]::ReadAllBytes("$bin/$name.exe")
 if([BitConverter]::ToUInt16($bytes,[BitConverter]::ToInt32($bytes,60)+4) -ne 34404){throw "Not x64"}
}
$msi="$Out/SoftLock-0.2.0-x64.msi"
$inst=(Resolve-Path installer/windows).Path
dotnet --roll-forward Major $wix build "$inst/product.wxs" -arch x64 -ext "$Tools/wixtoolset.ui.wixext/wixext5/WixToolset.UI.wixext.dll" -ext "$Tools/wixtoolset.util.wixext/wixext5/WixToolset.Util.wixext.dll" -d "ProductDisplayName=SoftLock" -d "ServiceName=SoftLockAgent" -d "ServiceDisplayName=SoftLock Agent" -d "ProductVersion=0.2.0.0" -d "BinDir=$bin" -d "TransparencyRtf=$inst/service-transparency.rtf" -o $msi
if($LASTEXITCODE){throw 'WiX build failed'}
dotnet --roll-forward Major $wix msi decompile $msi -x "$Out/extracted" -o "$Out/review.wxs"
if($LASTEXITCODE){throw 'MSI decompile failed'}
foreach($id in $map.Keys){
 $file=Get-ChildItem "$Out/extracted" -Recurse -File|Where-Object Name -eq $id
 if(!$file -or (Get-FileHash $file.FullName).Hash -ne (Get-FileHash "$bin/$($map[$id]).exe").Hash){throw "Mismatch $id"}
}
cargo metadata --format-version 1 --locked --offline --no-deps|ConvertFrom-Json|Select-Object -ExpandProperty packages|Select-Object name,version|ConvertTo-Json|Set-Content "$Out/workspace.json"
Copy-Item Cargo.lock,crates/softlock-app/package-lock.json $Out
$manifest=[ordered]@{classification='UNSIGNED RC - PHYSICAL QUALIFICATION BLOCKED - DO NOT INSTALL ON OWNER SYSTEM';source=$sha;tree=(git rev-parse "HEAD^{tree}");msiVersion="0.2.0.0";version='0.2.0';signed=$false;payload='4 x64 MSI files verified by SHA256';rust=(rustc -Vv);cargo=(cargo -V);node=(node -v);npm=(npm.cmd -v);wix='5.0.2';target='x86_64-pc-windows-msvc';feature='softlock-app/custom-protocol';utc=[DateTime]::UtcNow.ToString('o');artifacts=@{}}
foreach($item in @(Get-ChildItem "$bin/*.exe")+@(Get-Item $msi,"$Out/Cargo.lock","$Out/package-lock.json")+@(Get-ChildItem crates/softlock-app/dist -File -Recurse)){$manifest.artifacts[$item.Name]=(Get-FileHash $item.FullName).Hash}
$manifest|ConvertTo-Json -Depth 5|Set-Content "$Out/manifest.json"
$manifest.artifacts.GetEnumerator()|ForEach-Object {"$($_.Value)  $($_.Key)"}|Set-Content "$Out/SHA256SUMS.txt"
