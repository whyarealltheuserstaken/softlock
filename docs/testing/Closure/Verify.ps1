# Requires PowerShell in an offline staging directory. Does not launch or install SoftLock.
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$m=Get-Content "$root/manifest.json" -Raw|ConvertFrom-Json
if($m.source -ne '30a1499f7907cf407a3cfda0253cfc26876d97bf'){throw 'Unexpected source'}
$expected='7001CA4991E92BFDC5DB355A3DA5A660C577AAB53EC6CF545D2322234D168B3F'
if((Get-FileHash "$root/SoftLock-LAB-ONLY.msi").Hash -ne $expected){throw 'Unexpected MSI'}
foreach($prop in $m.artifacts.PSObject.Properties){
 $name=$prop.Name
 $path=if($name.EndsWith('.exe')){"bin/$name"}elseif($name -eq 'index.html'){"dist/$name"}elseif($name -match '\.(css|js)$'){"dist/assets/$name"}else{$name}
 if((Get-FileHash "$root/$path").Hash -ne $prop.Value){throw "Mismatch $name"}
}
"Verified package contents for $($m.source). Lab only."
