$ErrorActionPreference="Stop"
$root=$PSScriptRoot
$msi=Join-Path $root "SoftLock-0.2.0-x64.msi"
if((Get-FileHash $msi).Hash -ne "2BD7F33F45854456850E2E18873354505E5C8849865E44B516A685A66E7905B3"){throw "Unexpected MSI"}
foreach($line in Get-Content "$root/SHA256SUMS.txt"){
 if($line -notmatch "^([A-F0-9]{64})  ([A-Za-z0-9_./-]+)$" -or $line.Contains("..")){throw "Invalid checksum record"}
 $expected=$Matches[1]
 $name=$Matches[2]
 if((Get-FileHash -LiteralPath (Join-Path $root $name)).Hash -ne $expected){throw "Mismatch $name"}
}
"Verified RC files. Physical qualification blocked."
