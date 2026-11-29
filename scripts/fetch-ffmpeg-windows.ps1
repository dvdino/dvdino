# Завантажує готову статичну збірку FFmpeg для Windows (BtbN/FFmpeg-Builds, GPL)
# і кладе ffmpeg.exe та ffprobe.exe в папку інструментів.
# Береться найновіша стабільна гілка (nX.Y); якщо такої немає — master.
#
#   pwsh scripts/fetch-ffmpeg-windows.ps1 -Out src-tauri/tools
param(
  [Parameter(Mandatory = $true)][string]$Out
)
$ErrorActionPreference = "Stop"

$headers = @{ "User-Agent" = "dvdino-ci"; "Accept" = "application/vnd.github+json" }
if ($env:GH_TOKEN) { $headers["Authorization"] = "Bearer $env:GH_TOKEN" }
$rel = Invoke-RestMethod -Headers $headers -Uri "https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/tags/latest"

$names = $rel.assets | ForEach-Object { $_.name } | Where-Object { $_ -match "win64-gpl" -and $_ -match "\.zip$" }
Write-Host "Доступні збірки win64-gpl:"; $names | ForEach-Object { Write-Host "  $_" }

# Стабільні гілки: ffmpeg-n8.1-latest-win64-gpl-8.1.zip (без -shared)
$stable = $rel.assets | Where-Object { $_.name -match '^ffmpeg-n(\d+)\.(\d+)-latest-win64-gpl-\d+\.\d+\.zip$' } |
  Sort-Object { [int]($_.name -replace '^ffmpeg-n(\d+)\..*', '$1') }, { [int]($_.name -replace '^ffmpeg-n\d+\.(\d+)-.*', '$1') } |
  Select-Object -Last 1
$asset = if ($stable) { $stable } else { $rel.assets | Where-Object { $_.name -eq "ffmpeg-master-latest-win64-gpl.zip" } | Select-Object -First 1 }
if (-not $asset) { throw "Не знайшов збірку FFmpeg win64-gpl" }

$tmp = Join-Path $env:RUNNER_TEMP "ffmpeg"
New-Item -ItemType Directory -Force -Path $tmp, $Out, (Join-Path $Out "licenses") | Out-Null
Write-Host "Завантажую $($asset.browser_download_url)"
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile "$tmp/ffmpeg.zip"
$hash = (Get-FileHash "$tmp/ffmpeg.zip" -Algorithm SHA256).Hash
Expand-Archive "$tmp/ffmpeg.zip" -DestinationPath "$tmp/x" -Force

$ffmpeg = Get-ChildItem -Recurse -Path "$tmp/x" -Filter ffmpeg.exe | Select-Object -First 1
$ffprobe = Get-ChildItem -Recurse -Path "$tmp/x" -Filter ffprobe.exe | Select-Object -First 1
Copy-Item $ffmpeg.FullName, $ffprobe.FullName -Destination $Out
$lic = Get-ChildItem -Recurse -Path "$tmp/x" -Filter LICENSE.txt | Select-Object -First 1
if ($lic) { Copy-Item $lic.FullName (Join-Path $Out "licenses/ffmpeg-LICENSE.txt") }

Add-Content -Path (Join-Path $Out "BUILD-INFO.txt") -Value "ffmpeg/ffprobe: $($asset.browser_download_url) (sha256 $hash)"
& "$Out/ffmpeg.exe" -hide_banner -version | Select-Object -First 1
