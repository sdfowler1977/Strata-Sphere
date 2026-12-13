param($Source,$Stage,$Build,$Tools,$Jdk,$Platform,$Ndk)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if(!(Test-Path "$Stage/aicore-stage/AndroidManifest.xml")){throw 'Supply the matching RLLM Android staging directory.'}
$Source=(Resolve-Path $Source).Path
if(!(Test-Path "$Source/core/web_verification.rs")){throw "Use the RLLM sources with website verification support."}
$Stage=(Resolve-Path $Stage).Path
$pin='f63025d4a5fb2213d2f673e23abeb67208473c8e'
if((git -C $Source rev-parse HEAD) -ne $pin -or (git -C $Source -c core.filemode=false status --porcelain -- platform/com/local/client res core)){throw 'Use the clean Strata-Sphere core snapshot pinned in android-shared.ps1.'}
$libs=@{'arm64-v8a'='08B0E7B4FAD63D1A249055D114BCDD9A941E519875ECBCC6EB1325A30F68D209';'x86_64'='4BB52CF73DB731726B25825339F58BF6BE1D05D968BEF37B79B9579516461335'}
foreach($abi in $libs.Keys){if((Get-FileHash "$Stage/stage/lib/$abi/libclient.so").Hash -ne $libs[$abi]){throw "Unexpected shared core for $abi. Review the core separately before updating the pin."}}
$b=$Build
[xml]$doc=Get-Content "$Stage/aicore-stage/AndroidManifest.xml" -Raw
[xml]$app=Get-Content android/AndroidManifest.xml -Raw
$ns='http://schemas.android.com/apk/res/android'
$m=$doc.DocumentElement
$m.SetAttribute('package','io.stratasphere.mobile')
foreach($k in 'versionName','versionCode'){$null=$m.SetAttribute($k,$ns,$app.DocumentElement.GetAttribute($k,$ns))}
$application=$m.SelectSingleNode('application')
$null=$application.SetAttribute('label',$ns,'Strata-Sphere')
$null=$application.SetAttribute('icon',$ns,'@drawable/sphere')
$null=$application.SetAttribute('extractNativeLibs',$ns,'true')
$local=$application.SelectSingleNode('activity')
$null=$local.SetAttribute('exported',$ns,'false')
foreach($node in @($local.SelectNodes('intent-filter'))){$null=$local.RemoveChild($node)}
$phone=$doc.ImportNode($app.DocumentElement.SelectSingleNode('application/activity'),$true)
$null=$phone.SetAttribute('theme',$ns,'@android:style/Theme.Material.NoActionBar')
$null=$phone.SetAttribute('launchMode',$ns,'singleTop')
$null=$application.AppendChild($phone)
$null=$application.AppendChild($doc.ImportNode($app.DocumentElement.SelectSingleNode('application/provider'),$true))
$doc.Save("$b/AndroidManifest.xml")
New-Item -ItemType Directory -Force -Path "$b/gen","$b/res","$b/src" | Out-Null
Copy-Item "$Source/res/*" -Destination "$b/res" -Recurse
Copy-Item android/res/drawable/sphere.xml -Destination "$b/res/drawable/"
Copy-Item "$Source/platform/com/local/client/*.java" -Exclude SelfUpdate.java -Destination "$b/src"
$act="$b/src/Activity.java"
$java=[IO.File]::ReadAllText($act)
$java=$java.Replace('selfUpdate.update(state.optBoolean("auto_updates"),action.equals("resume"));','{if(action.equals("toggle_auto_updates"))io.stratasphere.mobile.Updates.toggle(this,state.optBoolean("auto_updates"));openSphereRoute();}')
$java=$java.Replace('JSONObject request=new JSONObject().put("op","event").put("defer_policy_commit",true)', 'if(state!=null)state.put("auto_updates",io.stratasphere.mobile.Updates.enabled(this));JSONObject request=new JSONObject().put("op","event").put("defer_policy_commit",true)')
$java=$java.Replace('selfUpdate.resumed();','').Replace('private final SelfUpdate selfUpdate=new SelfUpdate(this);','').Replace('selfUpdate.status()','getSharedPreferences("release-updates",0).getString("status","")')
if(!$java.Contains('Updates.enabled(this)') -or !$java.Contains('Updates.toggle(this,')){throw 'Phone settings are missing the independent updater.'}
$java=$java.Replace('private void dispatch(String action){dispatch(action,new JSONObject());}',@'
private boolean sphereOpened;
private void openSphereRoute(){
    if(sphereOpened||state==null)return;
    sphereOpened=true;
    String destination=getIntent().getStringExtra("sphere.page");
    if("web".equals(destination))getWindow().getDecorView().post(()->dispatch("web_browser"));
    else if("models".equals(destination))runOnUiThread(()->dispatch("chat_models"));
    else if("new".equals(destination)||"shared".equals(destination))getWindow().getDecorView().post(()->dispatch("connection_configure"));
}
private void dispatch(String action){dispatch(action,new JSONObject());}
'@)
$java=$java.Replace('header.addView(heading,new LinearLayout.LayoutParams(0,-1,1));','header.addView(heading,new LinearLayout.LayoutParams(0,-1,1));header.addView(icon("arrow_left","Return to Strata",()->finish()),new LinearLayout.LayoutParams(dp(48),dp(48)));')
$java=$java.Replace('?"RLLM":ui.optString("connection_label")','?"Phone models":ui.optString("connection_label")')
$java=$java.Replace('setIntent(intent);authorizationReturn(intent);','setIntent(intent);sphereOpened=false;openSphereRoute();authorizationReturn(intent);')
$field='String name=f.getString("key"),kind=f.optString("kind"),value=f.optString("value");'
$java=$java.Replace($field,$field+'if("shared".equals(getIntent().getStringExtra("sphere.page")) && "profile".equals(state.optString("dialog")) && state.optInt("edit_index")==9999 && value.isEmpty()){if(name.equals("name"))value="Strata";if(name.equals("endpoint")){String url=getIntent().getStringExtra("sphere.url");if(url!=null)value=url;getIntent().removeExtra("sphere.page");}}')
$java=$java.Replace('setTitle("RLLM · "', 'setTitle("Strata-Sphere · "')
if(!$java.Contains('getIntent().removeExtra("sphere.page")') -or !$java.Contains('private void openSphereRoute()') -or $java.Contains('selfUpdate.update(')){throw 'RLLM activity changed. Check integration points.'}
[IO.File]::WriteAllText($act,$java,[Text.UTF8Encoding]::new($false))
& "$Tools/aapt2.exe" compile --dir "$b/res" -o "$b/res.zip"
$resources=@("$b/res.zip")
foreach($res in Get-ChildItem "$Stage/aicore-stage/res" -Directory){
    $zip="$Stage/resources-$($res.Name).zip"
    if(!(Test-Path $zip)){throw "Missing RLLM resource archive $($res.Name)"}
    $resources+=$zip
}
& "$Tools/aapt2.exe" link -o "$b/stage/base.apk" -I $Platform --manifest "$b/AndroidManifest.xml" --min-sdk-version 26 --target-sdk-version 35 --custom-package com.local.client -A "$Stage/pack-assets" --java "$b/gen" @resources
$files=@('android/Sphere.java','android/Diagram.java','android/Updates.java')+@(Get-ChildItem "$b/src","$b/gen" -Filter '*.java' -Recurse|ForEach-Object FullName)
& "$Jdk/bin/javac.exe" --release 8 -encoding UTF-8 -cp "$Platform;$Stage/aicore-stage/jars/*" -d "$b/classes" @files
& "$Jdk/bin/jar.exe" --create --file "$b/classes.jar" -C "$b/classes" .
$items=@('--lib',$Platform,'--min-api','26','--output',"$b/stage","$b/classes.jar")+@(Get-ChildItem "$Stage/aicore-stage/jars" -Filter '*.jar'|ForEach-Object FullName)
$items|ForEach-Object {if($_ -match ' '){'"'+$_+'"'}else{$_}}|Set-Content -Encoding utf8NoBOM "$b/d8.args"
& "$Tools/d8.bat" "@$b/d8.args"
foreach($abi in 'arm64-v8a','x86_64'){
    Copy-Item "$Stage/stage/lib/$abi/libclient.so" -Destination "$b/stage/lib/$abi/"
}
Push-Location "$b/stage"
try{
    $parts=@(Get-ChildItem -File -Filter 'classes*.dex'| ForEach-Object Name)+@('lib/arm64-v8a/libsphere.so','lib/x86_64/libsphere.so','lib/arm64-v8a/libclient.so','lib/x86_64/libclient.so')
    & "$Tools/aapt.exe" add base.apk @parts
}finally{Pop-Location}
