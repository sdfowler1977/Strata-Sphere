#requires -Version 7.4
param([Parameter(Mandatory)] [string]$StrataInstaller)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if((Get-FileHash -LiteralPath $StrataInstaller).Hash -ne 'ee51b93df5ef0d445b1226ab2429ac0eabbe085385381bc356b684cd36c72d29'){throw 'Strata 0.2.29 Windows x64 checksum mismatch'}
    $b=Join-Path $root "build/setup-$([guid]::NewGuid())"
    New-Item -ItemType Directory -Path $b | Out-Null
    $env:SPHERE_VERSION=(cargo metadata --format-version 1 --offline --no-deps | ConvertFrom-Json).packages[0].version
    $env:STRATA_INSTALLER=(Resolve-Path -LiteralPath $StrataInstaller).Path
    $env:SPHERE_LAUNCHER="$b/launcher.exe"
    $env:SPHERE_COMPANION=(Resolve-Path 'dist/Strata-Sphere-windows-x64.exe').Path
    $flags=@('--edition','2021','--target','x86_64-pc-windows-msvc','-C','opt-level=2','-C','strip=symbols','--remap-path-prefix',"$root=Strata-Sphere")
    rustc @flags scripts/windows.rs -o $env:SPHERE_LAUNCHER
    rustc @flags --cfg setup scripts/windows.rs -o "$b/Strata-Sphere-Setup-x64.exe"
    & "$b/Strata-Sphere-Setup-x64.exe" "$b/check" --check-package
    $contents=@{'strata.exe'=$env:STRATA_INSTALLER;'launcher.exe'=$env:SPHERE_LAUNCHER;'bridge.exe'=$env:SPHERE_COMPANION}
    foreach($name in $contents.Keys){
        if((Get-FileHash -LiteralPath "$b/check/$name").Hash -ne (Get-FileHash -LiteralPath $contents[$name]).Hash){throw "Embedded $name verification failed"}
        Write-Output "$name verified"
    }
    Copy-Item -LiteralPath "$b/Strata-Sphere-Setup-x64.exe" -Destination dist/
}finally{
    Remove-Item Env:STRATA_INSTALLER,Env:SPHERE_LAUNCHER,Env:SPHERE_COMPANION,Env:SPHERE_VERSION -ErrorAction SilentlyContinue
    Pop-Location
}
