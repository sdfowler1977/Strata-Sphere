#requires -Version 7.4
param([Parameter(Mandatory)] [string]$StrataInstaller)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$root=Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    if((Get-FileHash -LiteralPath $StrataInstaller).Hash -ne 'ee51b93df5ef0d445b1226ab2429ac0eabbe085385381bc356b684cd36c72d29'){throw 'Strata 0.2.29 Windows x64 checksum mismatch'}
    $upstream=(Resolve-Path -LiteralPath $StrataInstaller).Path
    foreach($arch in 'x64','arm64'){
        $target=if($arch -eq 'arm64'){'aarch64'}else{'x86_64'}
        Write-Output "Checking Windows $arch"
        $b=Join-Path $root "build/setup-$([guid]::NewGuid())"
        New-Item -ItemType Directory -Path $b | Out-Null
        $env:SPHERE_VERSION='app'
        $env:STRATA_INSTALLER=$upstream
        $env:SPHERE_LAUNCHER="$b/launcher.exe"
        $env:SPHERE_COMPANION=(Resolve-Path "dist/Strata-Sphere-windows-$arch.exe").Path
        $flags=@('--edition','2021','--target',"$target-pc-windows-msvc",'-C','opt-level=2','-C','strip=symbols','--remap-path-prefix',"$root=Strata-Sphere")
        rustc @flags scripts/windows.rs -o $env:SPHERE_LAUNCHER
        rustc @flags --cfg setup scripts/windows.rs -o "$b/Strata-Sphere-Setup-$arch.exe"
        & "$b/Strata-Sphere-Setup-$arch.exe" "$b/check" --check-package
        $contents=@{'strata.exe'=$env:STRATA_INSTALLER;'launcher.exe'=$env:SPHERE_LAUNCHER;'bridge.exe'=$env:SPHERE_COMPANION}
        foreach($name in $contents.Keys){
            if((Get-FileHash -LiteralPath "$b/check/$name").Hash -ne (Get-FileHash -LiteralPath $contents[$name]).Hash){throw "Embedded $name verification failed"}
            Write-Output "$name verified"
        }
        $env:STRATA_INSTALLER="$b/update-only.bin"
        [IO.File]::WriteAllBytes($env:STRATA_INSTALLER,[byte[]]@())
        rustc @flags --cfg setup scripts/windows.rs -o "$b/Strata-Sphere-Update-$arch.exe"
        & "$b/Strata-Sphere-Update-$arch.exe" "$b/update" --check-package
        foreach($name in 'launcher.exe','bridge.exe'){
            if((Get-FileHash -LiteralPath "$b/update/$name").Hash -ne (Get-FileHash -LiteralPath $contents[$name]).Hash){throw "Update $name verification failed"}
        }
        if((Get-Item "$b/update/strata.exe").Length -ne 0){throw "Unexpected desktop in companion package"}
        Copy-Item -LiteralPath "$b/Strata-Sphere-Setup-$arch.exe" -Destination dist/
        Copy-Item -LiteralPath "$b/Strata-Sphere-Update-$arch.exe" -Destination "dist/Strata-Sphere-Companion-$arch.exe"
    }
}finally{
    Remove-Item Env:STRATA_INSTALLER,Env:SPHERE_LAUNCHER,Env:SPHERE_COMPANION,Env:SPHERE_VERSION -ErrorAction SilentlyContinue
    Pop-Location
}
