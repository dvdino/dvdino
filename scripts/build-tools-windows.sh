#!/usr/bin/env bash
# Збирає Windows-версії dvdauthor і spumux та бере xorriso з MSYS2.
# Запускається в GitHub Actions у шелі MSYS2 UCRT64 (див. .github/workflows/build.yml).
#
#   bash scripts/build-tools-windows.sh <папка-для-результату>
#
# dvdauthor збирається як звичайна Windows-програма (UCRT64) з невеликим патчем
# scripts/patches/dvdauthor-windows.patch. xorriso — готовий пакет MSYS2, йому
# потрібна msys-2.0.dll; усі потрібні DLL копіюються поруч з exe.
set -euo pipefail

OUT="${1:?вкажіть папку для результату}"
DVDAUTHOR_REPO="https://github.com/ldo/dvdauthor.git"
DVDAUTHOR_COMMIT="fe8fe3578f95f34889e7ed17591d02dceb4f42ed" # 0.7.2+ (листопад 2021)

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
WORK="$ROOT/tools-build"
mkdir -p "$WORK" "$OUT"
OUT="$(cd "$OUT" && pwd)"
LOG="$OUT/BUILD-INFO.txt"
: > "$LOG"

say() { echo "::group::$*"; }
done_() { echo "::endgroup::"; }

# ── Необовʼязкові пакети: назви в MSYS2 часом змінюються, тож ставимо по одному ──
say "Додаткові пакети MSYS2"
for p in mingw-w64-ucrt-x86_64-gettext-tools mingw-w64-ucrt-x86_64-gettext; do
  pacman -S --needed --noconfirm "$p" && break || echo "пакета $p немає — пробую інший"
done
done_

# ── dvdauthor + spumux ──────────────────────────────────────────────────────
say "dvdauthor: завантаження і патч"
rm -rf "$WORK/dvdauthor"
git clone --quiet "$DVDAUTHOR_REPO" "$WORK/dvdauthor"
cd "$WORK/dvdauthor"
git checkout --quiet "$DVDAUTHOR_COMMIT"
patch -p1 < "$ROOT/scripts/patches/dvdauthor-windows.patch"
done_

say "dvdauthor: autotools"
mkdir -p autotools m4
RPATH="$(find /ucrt64/share /usr/share -name config.rpath 2>/dev/null | head -1 || true)"
if [ -n "$RPATH" ]; then cp "$RPATH" autotools/; else touch autotools/config.rpath; fi
autoreconf -fi
done_

say "dvdauthor: configure"
./configure \
  --disable-dvdunauthor \
  --enable-default-video-format=PAL \
  LIBS="-lws2_32" \
  || { cat config.log | tail -80; exit 1; }
done_

say "dvdauthor: збірка"
# Збираємо лише те, що потрібно DVDino.
make -C src -k -j"$(nproc)" dvdauthor.exe spumux.exe
# libtool кладе справжні exe в src/.libs, а в src лишає маленькі обгортки.
for exe in dvdauthor spumux; do
  if [ -f "src/.libs/$exe.exe" ]; then cp "src/.libs/$exe.exe" "$OUT/"; else cp "src/$exe.exe" "$OUT/"; fi
done
echo "dvdauthor/spumux: $DVDAUTHOR_REPO @ $DVDAUTHOR_COMMIT + scripts/patches/dvdauthor-windows.patch (UCRT64)" >> "$LOG"
done_

# ── xorriso ─────────────────────────────────────────────────────────────────
say "xorriso"
pacman -S --needed --noconfirm xorriso
cp /usr/bin/xorriso.exe "$OUT/"
echo "xorriso: MSYS2 package $(pacman -Q xorriso)" >> "$LOG"
done_

# ── DLL-залежності: копіюємо все, що не входить у саму Windows ──────────────
say "DLL"
copy_deps() {
  local exe="$1"
  { ldd "$exe" || true; } | awk '{print $3}' | { grep -iE '^/(ucrt64|usr)/bin/' || true; } | while read -r dll; do
    local name; name="$(basename "$dll")"
    if [ ! -f "$OUT/$name" ]; then
      cp "$dll" "$OUT/"
      echo "  + $name"
      copy_deps "$OUT/$name"
    fi
  done
}
for exe in "$OUT"/dvdauthor.exe "$OUT"/spumux.exe "$OUT"/xorriso.exe; do
  echo "$(basename "$exe"):"
  copy_deps "$exe"
done
done_

# ── Ліцензії ────────────────────────────────────────────────────────────────
say "Ліцензії"
mkdir -p "$OUT/licenses"
cp "$WORK/dvdauthor/COPYING" "$OUT/licenses/dvdauthor-COPYING.txt"
for f in /usr/share/licenses/xorriso/* /usr/share/doc/xorriso/COPYING*; do
  [ -f "$f" ] && cp "$f" "$OUT/licenses/xorriso-$(basename "$f").txt" || true
done
done_

echo "Готово:"
ls -la "$OUT"
