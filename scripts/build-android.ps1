#requires -Version 7.4
param(
    $Tooling = 'C:/Users/Public/RLLM/tooling',
    $Jdk = "$Tooling/windows/jdk-17.0.21.1+2",
    $Tools = "$Tooling/windows/android-15",
    $Platform = "$Tooling/platform/android-35/android.jar",
    $Ndk = "$Tooling/windows/android-ndk-r28c/toolchains/llvm/prebuilt/windows-x86_64/bin"
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path $PSScriptRoot -Parent
$b = Join-Path $root "build/apk-$([guid]::NewGuid())"
$dist = Join-Path $root dist
$store = Join-Path $env:LOCALAPPDATA 'Strata-Sphere-Signing'
$oldJava = $env:JAVA_HOME
$oldPath = $env:Path
$env:JAVA_HOME = $Jdk
$env:Path = "$Jdk/bin;$oldPath"
Push-Location $root
try {
    New-Item -Force -ItemType Directory -Path "$b/stage","$b/classes",$dist,$store | Out-Null
    foreach($abi in 'arm64-v8a','x86_64') {
        $arch = if($abi -eq 'arm64-v8a'){'aarch64'}else{'x86_64'}
        $target = "$arch-linux-android"
        $lib = "$b/stage/lib/$abi"
        New-Item -ItemType Directory -Force $lib | Out-Null
        rustc --edition 2021 --crate-name sphere --crate-type cdylib --target $target -C opt-level=2 -C panic=abort -C "linker=$Ndk/clang.exe" -C "link-arg=--target=$($target)26" -C "link-arg=-Wl,-z,max-page-size=16384" -C "link-arg=-Wl,-soname,libsphere.so" --remap-path-prefix "$root=Strata-Sphere" src/main.rs -o "$lib/libsphere.so"
        & "$Ndk/llvm-strip.exe" --strip-unneeded "$lib/libsphere.so"
        $elf = & "$Ndk/llvm-readelf.exe" -l --dyn-syms "$lib/libsphere.so"
        if(!($elf -match 'Java_io_stratasphere_mobile_Sphere_render') -or ($elf -match '^\s*LOAD' | Where-Object {$_ -notmatch '0x4000\s*$'})){throw "Invalid JNI library for $abi"}
    }
    & "$Tools/aapt2.exe" compile --dir android/res -o "$b/res.zip"
    & "$Tools/aapt2.exe" link -o "$b/stage/base.apk" -I $Platform --manifest android/AndroidManifest.xml --min-sdk-version 26 --target-sdk-version 35 "$b/res.zip"
    & "$Jdk/bin/javac.exe" --release 8 -encoding UTF-8 -classpath $Platform -d "$b/classes" android/Sphere.java
    & "$Jdk/bin/jar.exe" --create --file "$b/classes.jar" -C "$b/classes" .
    & "$Tools/d8.bat" --lib $Platform --min-api 26 --output "$b/stage" "$b/classes.jar"
    Push-Location "$b/stage"
    try { & "$Tools/aapt.exe" add base.apk classes.dex lib/arm64-v8a/libsphere.so lib/x86_64/libsphere.so }
    finally { Pop-Location }
    & "$Tools/zipalign.exe" -f -P 16 4 "$b/stage/base.apk" "$b/aligned.apk"
    $key = "$store/sphere.p12"
    $pw = "$store/password.dpapi"
    $dpapi = [Security.Cryptography.ProtectedData]
    $scope = [Security.Cryptography.DataProtectionScope]::CurrentUser
    if(!(Test-Path $pw)){
        if(Test-Path $key){throw 'Restore the signing password before building.'}
        $secret = [Security.Cryptography.RandomNumberGenerator]::GetBytes(36)
        [IO.File]::WriteAllBytes($pw,$dpapi::Protect($secret,$null,$scope))
    }
    $env:SPHERE_PASS = [Convert]::ToBase64String($dpapi::Unprotect([IO.File]::ReadAllBytes($pw),$null,$scope))
    if(!(Test-Path $key)){
        & "$Jdk/bin/keytool.exe" -genkeypair -alias sphere -keyalg RSA -keysize 3072 -validity 10000 -storetype PKCS12 -keystore $key -storepass:env SPHERE_PASS -keypass:env SPHERE_PASS -dname 'CN=Strata-Sphere' -noprompt
    }
    & "$Tools/apksigner.bat" sign --ks $key --ks-key-alias sphere --ks-pass env:SPHERE_PASS --key-pass env:SPHERE_PASS --out "$b/Strata-Sphere.apk" "$b/aligned.apk"
    & "$Tools/apksigner.bat" verify --verbose "$b/Strata-Sphere.apk"
    & "$Tools/zipalign.exe" -c -P 16 4 "$b/Strata-Sphere.apk"
    Copy-Item -LiteralPath "$b/Strata-Sphere.apk" -Destination "$dist/Strata-Sphere.apk"
} finally {
    Remove-Item Env:SPHERE_PASS -ErrorAction SilentlyContinue
    $env:JAVA_HOME = $oldJava
    $env:Path = $oldPath
    Pop-Location
}
