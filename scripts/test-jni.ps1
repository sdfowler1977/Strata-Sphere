#requires -Version 7.4
param($Jdk = 'C:/Users/Public/RLLM/tooling/windows/jdk-17.0.21.1+2')
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path $PSScriptRoot -Parent
$tmp = Join-Path $root "build/smoke-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $tmp | Out-Null
$prior = $env:LOCALAPPDATA
$priorLink = $env:SPHERE_LINK
Push-Location $root
try {
    rustc --edition 2021 --crate-type cdylib --crate-name sphere --target x86_64-pc-windows-msvc --cfg 'feature="jni-test"' -A dead_code src/main.rs -o "$tmp/sphere.dll"
    & "$Jdk/bin/javac.exe" --release 8 -d $tmp scripts/Sphere.java
    $env:LOCALAPPDATA = $tmp
    foreach($arch in 'arm64','x64'){
        $file = Join-Path $root "dist/Strata-Sphere-windows-$arch.exe"
        $socket = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
        $socket.Start()
        $addr = $socket.LocalEndpoint.ToString()
        $second = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback,0)
        $second.Start()
        $other = $second.LocalEndpoint.ToString()
        $socket.Stop()
        $second.Stop()
        $env:SPHERE_LINK = & $file pair $addr
        $child = Start-Process -FilePath $file -ArgumentList 'serve',"$addr,$other",'0' -WindowStyle Hidden -PassThru -RedirectStandardOutput "$tmp/$arch.log"
        try {
            for($i=0;$i -lt 60;$i++){
                if((Get-Content "$tmp/$arch.log" -Raw) -match 'listening'){break}
                Start-Sleep -Milliseconds 50
            }
            if($child.HasExited){throw 'Companion stopped'}
            $r = '{"op":"ping"}' | & $file request | ConvertFrom-Json
            if($r.protocol -ne 'sphere1'){throw 'Ping failed'}
            & "$Jdk/bin/java.exe" -Xcheck:jni -cp $tmp io.stratasphere.mobile.Sphere "$tmp/sphere.dll"
            $env:SPHERE_LINK = $env:SPHERE_LINK.Replace($addr,$other)
            $r = '{"op":"ping"}' | & $file request | ConvertFrom-Json
            if($r.protocol -ne 'sphere1'){throw 'Alternate route failed'}
            Write-Output "$arch verified on both routes"
        } finally {
            if(!$child.HasExited){$child.Kill();$child.WaitForExit()}
        }
    }
} finally {
    $env:LOCALAPPDATA = $prior
    $env:SPHERE_LINK = $priorLink
    Pop-Location
}
