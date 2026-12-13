# Lädt das offizielle 7-Zip (github.com/ip7z/7zip, MSI) und legt 7z.exe + 7z.dll als Sidecar
# nach src-tauri/binaries. Wird vor jedem Build unter Windows gebraucht.
$ErrorActionPreference = 'Stop'
$Ver = '26.06'
$V = $Ver -replace '\.', ''
$Base = "https://github.com/ip7z/7zip/releases/download/$Ver"
$Dir = Join-Path $PSScriptRoot '..\src-tauri\binaries'
New-Item -ItemType Directory -Force -Path $Dir | Out-Null
$Tmp = Join-Path ([IO.Path]::GetTempPath()) ("7zip-" + [guid]::NewGuid())
New-Item -ItemType Directory -Force -Path $Tmp | Out-Null
try {
  $Msi = Join-Path $Tmp "7z$V-x64.msi"
  Invoke-WebRequest -Uri "$Base/7z$V-x64.msi" -OutFile $Msi
  # Administrative Installation = MSI nur auspacken, nichts installieren
  $Out = Join-Path $Tmp 'x'
  $p = Start-Process msiexec.exe -ArgumentList @('/a', "`"$Msi`"", '/qn', "TARGETDIR=`"$Out`"") -Wait -PassThru
  if ($p.ExitCode -ne 0) { throw "msiexec Fehler $($p.ExitCode)" }
  $Exe = Get-ChildItem -Path $Out -Recurse -Filter '7z.exe' | Select-Object -First 1
  if (-not $Exe) { throw '7z.exe nicht im MSI gefunden' }
  Copy-Item $Exe.FullName (Join-Path $Dir '7zz-x86_64-pc-windows-msvc.exe') -Force
  Copy-Item (Join-Path $Exe.DirectoryName '7z.dll') (Join-Path $Dir '7z.dll') -Force
  Copy-Item (Join-Path $Exe.DirectoryName 'License.txt') (Join-Path $Dir '7-Zip-License.txt') -Force
  Write-Host "7-Zip $Ver -> binaries\7zz-x86_64-pc-windows-msvc.exe + 7z.dll"
} finally {
  Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
}
