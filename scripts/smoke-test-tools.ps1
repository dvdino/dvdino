# Перевіряє, що вбудовані інструменти працюють самі по собі на чистій Windows
# (без MSYS2 у PATH) і разом складаються в справжній DVD:
#   тестове відео → меню з кнопкою (spumux) → VIDEO_TS (dvdauthor) → ISO (IMAPI2FS, сама Windows).
#
#   pwsh scripts/smoke-test-tools.ps1 -Tools src-tauri/tools -Work smoke -IsoTool src-tauri/target/release/dvdino-iso.exe
param(
  [Parameter(Mandatory = $true)][string]$Tools,
  [Parameter(Mandatory = $true)][string]$Work,
  [Parameter(Mandatory = $true)][string]$IsoTool
)
$ErrorActionPreference = "Stop"
$Tools = (Resolve-Path $Tools).Path
$IsoTool = (Resolve-Path $IsoTool).Path
New-Item -ItemType Directory -Force -Path $Work | Out-Null
$Work = (Resolve-Path $Work).Path
Set-Location $Work

# Лише папка інструментів і сама Windows — як на компʼютері користувача.
$env:PATH = "$Tools;$env:SystemRoot\System32;$env:SystemRoot"

function Run([string]$title, [string]$cmd) {
  Write-Host "::group::$title"
  Write-Host "> $cmd"
  # Якщо команда сама пише у файл (>), її повідомлення не можна змішувати з цим файлом.
  if ($cmd -match '>') { cmd /c "$cmd" | Out-Host } else { cmd /c "$cmd 2>&1" | Out-Host }
  $code = $LASTEXITCODE
  Write-Host "::endgroup::"
  return $code
}

function Need([bool]$ok, [string]$what) {
  if (-not $ok) { Write-Host "::error::$what"; exit 1 }
  Write-Host "OK: $what"
}

# 1. Кожен інструмент запускається і показує версію
$v = cmd /c "ffmpeg -hide_banner -version 2>&1" | Out-String;   Need ($v -match "ffmpeg version") "ffmpeg запускається"
$v = cmd /c "ffprobe -hide_banner -version 2>&1" | Out-String;  Need ($v -match "ffprobe version") "ffprobe запускається"
$v = cmd /c "dvdauthor -h 2>&1" | Out-String;                   Need ($v -match "version") "dvdauthor запускається"
$v = cmd /c "spumux -h 2>&1" | Out-String;                      Need ($v -match "version") "spumux запускається"

# 2. Тестове відео (5 с, PAL, MPEG-2 + AC-3)
Run "Відео" "ffmpeg -hide_banner -y -f lavfi -i testsrc2=size=720x576:rate=25 -f lavfi -i sine=frequency=440:sample_rate=48000 -t 5 -target pal-dvd -aspect 4:3 -c:a ac3 -b:a 192k title.mpg" | Out-Null
Need (Test-Path title.mpg) "title.mpg створено"

# 3. Меню: фон + картинка підсвітки кнопки
Run "Фон меню" "ffmpeg -hide_banner -y -f lavfi -i color=c=0x2A0F6B:size=720x576:rate=25 -f lavfi -i anullsrc=r=48000:cl=stereo -t 2 -target pal-dvd -aspect 4:3 -c:a ac3 -b:a 192k menu.mpg" | Out-Null
Run "Підсвітка" "ffmpeg -hide_banner -y -f lavfi -i color=c=black@0.0:size=720x576,format=rgba,drawbox=x=100:y=400:w=300:h=60:color=0xAEFF00@1.0:t=fill -frames:v 1 -update 1 highlight.png" | Out-Null
Need (Test-Path highlight.png) "highlight.png створено"

@"
<subpictures format="PAL">
  <stream>
    <spu start="00:00:00.00" force="yes" highlight="highlight.png" select="highlight.png">
      <button name="play" x0="100" y0="400" x1="400" y1="460" />
    </spu>
  </stream>
</subpictures>
"@ | Set-Content -Encoding utf8 spumux.xml
Run "spumux" "spumux -m dvd spumux.xml < menu.mpg > menu_spu.mpg 2> spumux.log" | Out-Null
Get-Content spumux.log | Out-Host
Need ((Test-Path menu_spu.mpg) -and (Get-Item menu_spu.mpg).Length -gt 10000) "spumux додав кнопку до меню"

# 4. Структура DVD
@"
<dvdauthor jumppad="yes">
  <vmgm>
    <menus>
      <video format="pal" aspect="4:3" />
      <pgc entry="title">
        <vob file="menu_spu.mpg" />
        <button name="play">jump title 1;</button>
        <post>jump cell 1;</post>
      </pgc>
    </menus>
  </vmgm>
  <titleset>
    <titles>
      <video format="pal" aspect="4:3" />
      <pgc>
        <vob file="title.mpg" chapters="0,0:02" />
        <post>call vmgm menu 1;</post>
      </pgc>
    </titles>
  </titleset>
</dvdauthor>
"@ | Set-Content -Encoding utf8 dvd.xml
if (Test-Path dvd) { Remove-Item -Recurse -Force dvd }
Run "dvdauthor" "dvdauthor -o dvd -x dvd.xml" | Out-Null
Need (Test-Path dvd/VIDEO_TS/VIDEO_TS.IFO) "dvdauthor створив VIDEO_TS"
Need (Test-Path dvd/VIDEO_TS/VTS_01_1.VOB) "у VIDEO_TS є відео"

# 5. ISO-образ засобами Windows (IMAPI2FS: ISO 9660 + UDF 1.02) — так само, як у програмі.
Write-Host "::group::IMAPI2FS"
& $IsoTool iso (Join-Path $Work "dvd") (Join-Path $Work "dvdino-test.iso") --label "DVDINO TEST" | Out-Host
$code = $LASTEXITCODE
Write-Host "::endgroup::"
Need ($code -eq 0 -and (Test-Path dvdino-test.iso) -and (Get-Item dvdino-test.iso).Length -gt 100000) "IMAPI2FS створив ISO"

# 6. Образ відкривається як диск, і в ньому ті самі файли VIDEO_TS
$iso = (Resolve-Path dvdino-test.iso).Path
$img = Mount-DiskImage -ImagePath $iso -PassThru
try {
  $letter = ($img | Get-Volume).DriveLetter
  Need ([bool]$letter) "ISO підключається як диск"
  foreach ($f in Get-ChildItem dvd/VIDEO_TS) {
    $g = Get-Item "${letter}:\VIDEO_TS\$($f.Name)" -ErrorAction SilentlyContinue
    Need ($g -and $g.Length -eq $f.Length) "в ISO є $($f.Name) того самого розміру"
  }
  $fs = (Get-Volume -DriveLetter $letter).FileSystem
  Write-Host "Файлова система образу: $fs"
  Need ($fs -match "UDF") "образ має файлову систему UDF"
} finally {
  Dismount-DiskImage -ImagePath $iso | Out-Null
}

# 7. Список приводів через IMAPI2 не падає (на сервері CI приводів немає — це нормально)
& $IsoTool drives | Out-Host

Get-ChildItem dvd/VIDEO_TS | Format-Table Name, Length
Write-Host "Усі інструменти працюють на Windows і разом роблять DVD."
