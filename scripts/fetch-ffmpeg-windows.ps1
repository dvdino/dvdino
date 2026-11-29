# Завантажує готову статичну збірку FFmpeg для Windows (BtbN/FFmpeg-Builds, GPL)
# і кладе ffmpeg.exe та ffprobe.exe в папку інструментів.
#
#   pwsh scripts/fetch-ffmpeg-windows.ps1 -Out src-tauri/tools
param(
  [Parameter(Mandatory = $true)][string]$Out,
  [string]$Branch = "9.0"
)
$ErrorActionPreference = "Stop"

$name = "ffmpeg-n$Branch-latest-win64-gpl-$Branch"
$url = "https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/$name.zip"
$tmp = Join-Path $env:RUNNER_TEMP "ffmpeg"
New-Item -ItemType Directory -Force -Path $tmp, $Out, (Join-Path $Out "licenses") | Out-Null

Write-Host "Завантажую $url"
Invoke-WebRequest -Uri $url -OutFile "$tmp/ffmpeg.zip"
$hash = (Get-FileHash "$tmp/ffmpeg.zip" -Algorithm SHA256).Hash
Expand-Archive "$tmp/ffmpeg.zip" -DestinationPath $tmp -Force

$bin = Join-Path $tmp "$name/bin"
Copy-Item "$bin/ffmpeg.exe", "$bin/ffprobe.exe" -Destination $Out
Copy-Item (Join-Path $tmp "$name/LICENSE.txt") (Join-Path $Out "licenses/ffmpeg-LICENSE.txt") -ErrorAction SilentlyContinue

Add-Content -Path (Join-Path $Out "BUILD-INFO.txt") -Value "ffmpeg/ffprobe: $url (sha256 $hash)"
& "$Out/ffmpeg.exe" -hide_banner -version | Select-Object -First 1
