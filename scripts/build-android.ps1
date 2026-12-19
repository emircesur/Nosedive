param([string]$Out = "target/android/Nosedive-Android.apk")
$ErrorActionPreference = 'Stop'
function Invoke-BuildTool {
    param([string]$Tool, [string[]]$Arguments)
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Tool exited with $LASTEXITCODE" }
}
$root = Split-Path -Parent $PSScriptRoot
$sdk = $env:ANDROID_HOME
if (!$sdk) { $sdk = "$env:LOCALAPPDATA\Android\Sdk" }
$bt = "$sdk\build-tools\36.0.0"
$lib = "$sdk\platforms\android-35\android.jar"
$tools = "$env:JAVA_HOME\bin"
$dest = [IO.Path]::GetFullPath((Join-Path (Get-Location) $Out))
$work = Join-Path $root "target\android"
$stage = Join-Path $work ([guid]::NewGuid().ToString('N'))
$src = "$root\apps\android"
$desktop = "$root\apps\desktop"
foreach ($dir in @("$stage\classes","$stage\dex","$stage\res\drawable","$stage\assets",(Split-Path $dest))) {
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
}
Copy-Item "$desktop\dist\*" "$stage\assets" -Recurse
Copy-Item "$desktop\src-tauri\icons\icon.png" "$stage\res\drawable\mark.png"
Copy-Item "$root\LICENSE" "$stage\assets\LICENSE.txt"
foreach ($module in @('react','react-dom','scheduler','lucide-react','@tauri-apps/api')) {
    $id = $module.Replace('/','-')
    Get-ChildItem "$desktop\node_modules\$module\LICENSE*" | ForEach-Object {
        Copy-Item $_.FullName "$stage\assets\$id-$($_.Name).txt"
    }
}
Invoke-BuildTool "$bt\aapt2.exe" @("compile","--dir","$stage\res","-o","$stage\res.zip")
Invoke-BuildTool "$bt\aapt2.exe" @("link","-I",$lib,"--manifest","$src\AndroidManifest.xml","--min-sdk-version","26","--target-sdk-version","35","-o","$stage\raw.apk","$stage\res.zip")
Invoke-BuildTool "$tools\javac.exe" @("--release","8","-encoding","UTF-8","-classpath",$lib,"-d","$stage\classes","$src\MainActivity.java")
Invoke-BuildTool "$tools\jar.exe" @("--create","--file","$stage\classes.jar","-C","$stage\classes",".")
Invoke-BuildTool "$bt\d8.bat" @("--min-api","26","--lib",$lib,"--output","$stage\dex","$stage\classes.jar")
Invoke-BuildTool "$tools\jar.exe" @("uf","$stage\raw.apk","-C","$stage\dex","classes.dex","-C",$stage,"assets")
Invoke-BuildTool "$bt\zipalign.exe" @("-p","-f","4","$stage\raw.apk","$stage\aligned.apk")
$store = "$work\debug.jks"
if (!(Test-Path $store)) {
    Invoke-BuildTool "$tools\keytool.exe" @("-genkeypair","-keystore",$store,"-storepass","android","-keypass","android","-alias","androiddebugkey","-keyalg","RSA","-keysize","2048","-validity","3650","-dname","CN=Android Debug,O=Android,C=US")
}
Invoke-BuildTool "$bt\apksigner.bat" @("sign","--ks",$store,"--ks-pass","pass:android","--v4-signing-enabled","false","--out",$dest,"$stage\aligned.apk")
Invoke-BuildTool "$bt\apksigner.bat" @("verify",$dest)
$sum = (Get-FileHash -LiteralPath $dest -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -Encoding ascii -LiteralPath "$dest.sha256" -Value "$sum  $(Split-Path -Leaf $dest)"
Write-Output $dest
