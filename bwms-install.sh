#!/usr/bin/env bash
# bwms-install.sh — installs the Black Wall Mod System: makes Cyberpunk 2077 load
# the bwms dylib (adds an LC_LOAD_DYLIB and signs the .app ad-hoc with the
# entitlements BWMS requires). Uses only BASE macOS tools (codesign, xattr) + the native
# bwms-helper — ZERO Xcode/Python. Backup + reversible.
#
# Usage:  ./bwms-install.sh "/path/to/Cyberpunk 2077"            (install)
#         ./bwms-install.sh --restore "/path/to/Cyberpunk 2077"  (revert)
set -uo pipefail

GAME_DIR="${2:-${1:-$HOME/Library/Application Support/Steam/steamapps/common/Cyberpunk 2077}}"
[ "${1:-}" = "--restore" ] && MODE=restore || MODE=install
APP="$GAME_DIR/Cyberpunk2077.app"
BIN="$APP/Contents/MacOS/Cyberpunk2077"
CACHE="$GAME_DIR/r6/cache/final.redscripts"
RED4="$GAME_DIR/red4ext"
BAK="$RED4/Cyberpunk2077-original.bin"   # OUTSIDE the .app bundle (else it breaks the seal)
# The store's seal of the bundle, kept next to the binary backup: the backup binary carries the store's own signature, and that signature
# validates against the seal it was shipped with. Restore verifies the bundle after putting both back.
SELO="$APP/Contents/_CodeSignature/CodeResources"
BAK_SELO="$RED4/Cyberpunk2077-original-CodeResources"
LIB_APP_LEGADA="$APP/Contents/MacOS/libcp77_console.dylib"
REPOSTO=""
ENT="$RED4/_bwms_entitlements.plist"
HERE="$(cd "$(dirname "$0")" && pwd)"
DYLIB_SRC="${BWMS_DYLIB_SRC:-$HERE/libcp77_console.dylib}"
[ -f "$DYLIB_SRC" ] || DYLIB_SRC="$HERE/cp77-console/target/release/libcp77_console.dylib"
NEW_PATH='@executable_path/../../../red4ext/libcp77_console.dylib'
# native helper (replaces otool/python3, which are Xcode CLT and absent on a clean Mac)
HELPER="${BWMS_HELPER:-$HERE/bwms-helper}"
# -f garante FILE (-x passa pra diretório). No pacote o helper é o arquivo ao lado deste script; no layout dev é o
# 2º binário do crate bwms, compilado com `cargo build --profile helper --bin bwms-helper` dentro de bwms/.
{ [ -f "$HELPER" ] && [ -x "$HELPER" ]; } || HELPER="$HERE/bwms/target/helper/bwms-helper"

[ -f "$BIN" ] || { echo "error: binary not found at $BIN"; exit 1; }

# Read the installed app's bundle id once for the store checks and macOS startup preferences.
BUNDLE_ID="$(defaults read "$APP/Contents/Info" CFBundleIdentifier 2>/dev/null || true)"
# The native offsets in the bwms dylib only cover the supported build. On the supported build,
# CFBundleShortVersionString is "2.5.0".
SUPPORTED_VER="Steam 2.5.0/2.5.1, GOG 2.5.0"
SHA_EXECUTAVEL_GOG_250="aadfdbdf145d6b7bc67f0898b4718d00816d84f0e6f1b7bf1057e04522b3f9ce"

validar_backup_do_executavel() {
  [ -f "$BAK" ] || { echo "No executable backup found. Use Steam's Verify integrity or GOG Galaxy's Repair."; return 1; }
  "$HELPER" same-build "$BIN" "$BAK"
  case $? in
    0) ;;
    1) echo "The executable backup belongs to a different build. Use Steam's Verify integrity or GOG Galaxy's Repair."; return 1 ;;
    *) echo "Could not verify the executable backup. Use the complete BWMS kit or repair the game through the launcher."; return 1 ;;
  esac
  if "$HELPER" has "$BAK" libcp77_console.dylib; then
    echo "The executable backup contains BWMS."
    return 1
  fi
}

# GOG Galaxy running: it verifies/repairs the game on launch and puts the ORIGINAL binary back,
# silently undoing this install. Steam does not do that, which is why only GOG users saw "it worked
# and then stopped working". Warn while it can still be acted on.
if [ "$MODE" = install ] && { pgrep -x "GOG Galaxy" >/dev/null 2>&1 || pgrep -f "GalaxyClient" >/dev/null 2>&1; }; then
  echo "NOTE: GOG Galaxy is running. It repairs the game on launch and will undo this install."
  echo "  Either quit Galaxy and launch Cyberpunk2077.app directly (it runs fully offline),"
  echo "  or in Galaxy: Cyberpunk 2077 > Manage installation > Configure > Features >"
  echo "  turn OFF automatic updates. Never use Verify/Repair after installing BWMS."
  echo
fi

# The installer's fingerprint must match before writing a dylib or compiling any script that calls it.
# Restore stays available even for unsupported builds or when the fingerprint files are missing.
if [ "$MODE" = install ]; then
  LOJA_DO_EXECUTAVEL="$("$HELPER" known-build "$BIN" 2>/dev/null)"
  case $? in
    0) ;;
    1)
      echo "STOPPED — this is not a supported BWMS build. No game files were modified."
      if perfil_detectado="$("$HELPER" build-profile "$BIN" 2>/dev/null)"; then
        echo "  Build detectada: ${perfil_detectado% *}."
      fi
      echo "  O runtime deste pacote aceita $SUPPORTED_VER."
      exit 1
      ;;
    *)
      echo "STOPPED — could not verify the executable identity. Use the complete BWMS kit or verify the game through its launcher."
      exit 1
      ;;
  esac
  perfil_detectado="$("$HELPER" build-profile "$BIN")" || exit 1
  read -r loja versao hash <<< "$perfil_detectado"
  [ "$loja" = "$LOJA_DO_EXECUTAVEL" ] || exit 1
  case "$loja $versao" in
    "Steam 2.5.0") arquivo="bwms-build-conhecida.txt"; executor=0x101099fbc; quantidade=24 ;;
    "Steam 2.5.1") arquivo="bwms-build-conhecida-steam251.txt"; executor=0x1033c60fc; quantidade=25 ;;
    "GOG 2.5.0") arquivo="bwms-build-conhecida-gog.txt"; executor=0x104199490; quantidade=24 ;;
    *) echo "Build sem impressão digital do BWMS: $loja $versao."; exit 1 ;;
  esac
  FINGERPRINT=""
  for cand in "$HERE/$arquivo" "$HERE/files/$arquivo" "$HERE/cp77-console/dados/$arquivo"; do
    [ -r "$cand" ] && FINGERPRINT="$cand" && break
  done
  if [ -z "$FINGERPRINT" ]; then
    echo "A impressão digital de $loja $versao está ausente. Use o pacote completo do BWMS."
    exit 1
  fi

  bytes_do_jogo() {
    local offset=$(( $1 - 0x100000000 ))
    dd if="$BIN" bs=1 skip="$offset" count=8 2>/dev/null | xxd -p
  }

  ok=0
  total=0
  while read -r vm esperado extra; do
    case "$vm" in \#*|"") continue ;; esac
    if [[ ! "$vm" =~ ^0x10[0-9a-fA-F]{7}$ || ! "$esperado" =~ ^[0-9a-f]{16}$ || -n "$extra" ]]; then
      echo "Impressão digital inválida em $FINGERPRINT. Use o pacote completo do BWMS."
      exit 1
    fi
    total=$((total + 1))
    [ "$(bytes_do_jogo "$vm")" = "$esperado" ] && ok=$((ok + 1))
  done < "$FINGERPRINT"
  if [ "$total" -ne "$quantidade" ] || [ "$ok" -ne "$total" ] || [ "$(bytes_do_jogo "$executor")" != fc6fbaa9fa6701a9 ]; then
    echo "Instalação interrompida. Impressão digital incompatível com $loja $versao ($ok/$total pontos)."
    echo "Verifique a integridade do jogo pela loja e tente novamente."
    exit 1
  fi
  echo "[0/6] impressão digital de $loja $versao verificada ($ok/$total pontos)"

  bibliotecas_do_executavel="$("$HELPER" info "$BIN")" || {
    echo "[0/6] bwms-helper could not read the executable. Check the BWMS kit and the game installation."
    exit 1
  }
  # An injected executable cannot replace an unusable store backup.
  executavel_injetado=nao
  if [[ "$bibliotecas_do_executavel" == *libcp77_console.dylib* ]]; then
    executavel_injetado=sim
    validar_backup_do_executavel || exit 1
  fi
fi

# ---------------------------------------------------------------- third-party framework check
# Framework scripts and macOS plugins can clash with BWMS. A Windows DLL alone is inert.
if [ "$MODE" = install ]; then
  [ -x "$HELPER" ] || { echo "ERROR: bwms-helper not found or not executable"; exit 1; }
  terceiros="$("$HELPER" frameworks "$GAME_DIR")" || { echo "ERROR: could not check for conflicting frameworks"; exit 1; }
  if [ -n "$terceiros" ]; then
    echo "BWMS will skip the following framework copies when compiling scripts:"
    while IFS= read -r onde; do
      printf '  %s/%s\n' "$GAME_DIR" "$onde"
    done <<< "$terceiros"
  fi
fi

# GOG keeps metadata next to the game or under Contents/Resources on macOS.
# A copy missing these files (manual copy, interrupted install, etc.)
# can be internally broken in ways unrelated to bwms — CDPR's own binary asserts/crashes on launch
# even 100% vanilla (confirmed by testing: EXC_BREAKPOINT deep in the game's own code, zero bwms
# involved). Warn here so the symptom isn't mistaken for a bwms bug — patching a broken install
# doesn't make it MORE broken, but it also won't fix the underlying issue.
if [ "$MODE" = "install" ]; then
  # Full Disk Access up-front probe (2.8): the LC_LOAD insert (step 4) and re-sign (step 5) both
  # write INSIDE the .app bundle. On a Mac without Full Disk Access — common on GOG copies and on
  # ANY game kept on an EXTERNAL disk — macOS App Management blocks that write with EPERM. Probe it
  # NOW with a throwaway file so we fail fast with instructions, instead of dying mid-bake.
  PROBE="$APP/Contents/MacOS/.bwms-fda-probe"
  if ! ( : > "$PROBE" ) 2>/dev/null; then
    echo "============================================================"
    echo "  CAN'T WRITE INSIDE THE GAME — Full Disk Access needed"
    echo "============================================================"
    echo "macOS is blocking writes inside Cyberpunk2077.app (App Management protection)."
    echo "This is common on GOG installs and on games kept on an EXTERNAL disk."
    echo "To fix:"
    echo "  1) System Settings > Privacy & Security > Full Disk Access > enable Terminal"
    echo "  2) FULLY QUIT Terminal (Cmd+Q, not just the window)"
    echo "  3) reopen Terminal and run this installer again"
    exit 1
  fi
  rm -f "$PROBE" 2>/dev/null || true

  # Partial/previous bake detection (2.8): a crashed insert can leave the helper's temp file
  # behind. That's a broken-in-progress bake, not a clean state — clear it and, if a backup
  # exists, point the user at --restore so a retry starts from a known-good binary rather than
  # the misleading "already in the binary".
  if [ -f "$BIN.bwms-tmp" ]; then
    echo "NOTE: found leftover from an interrupted install ($BIN.bwms-tmp) — cleaning it up."
    rm -f "$BIN.bwms-tmp" 2>/dev/null || true
    [ -f "$BAK" ] && echo "  If the game won't launch, restore first:  $0 --restore \"$GAME_DIR\""
  fi

  case "$BUNDLE_ID" in
    *.gog)
      GOG_INFO=
      for info in "$GAME_DIR"/goggame-*.info "$GAME_DIR/Contents/Resources"/goggame-*.info "$GAME_DIR/.."/goggame-*.info; do
        if [ -f "$info" ]; then
          GOG_INFO="$info"
          break
        fi
      done
      if [ -z "$GOG_INFO" ]; then
        echo "WARNING: BWMS could not find GOG metadata (goggame-*.info)."
        echo "If the unmodified game fails to launch, use Galaxy's Verify/Repair before installing BWMS."
      fi
      ;;
  esac

  # The boot level lives only in red4ext/bwms.toml (written below with "To gameplay" on a fresh install; the in-game
  # "Skip boot" selector rewrites it). Dotfile markers a previous version or test left in $HOME must not override that.
  rm -f "$HOME/.bwms-skipintro" "$HOME/.bwms-fire-start" "$HOME/.bwms-autocontinue" "$HOME/.bwms-boot-attempt"
  # Also clear the /tmp session markers (2.7) so "ship pure" is real — these are the per-boot
  # counterparts of the ~/.bwms-* markers above and must not carry across a fresh install either.
  rm -f /tmp/bwms-skipintro /tmp/bwms-fire-start /tmp/bwms-autocontinue /tmp/bwms-boot-attempt
fi

# sign the BUNDLE (.app) ad-hoc, re-sealing the modified binary with ONLY the
# hardened-runtime relaxations the mod needs (see write_ents). We deliberately do
# NOT keep CDPR's identity entitlements: on an ad-hoc signature AMFI kills the game
# at launch ("cannot be opened" / Steam "OS Error 256").
sign_app() {
  [ -f "$ENT" ] && [ -s "$ENT" ] || return 1
  codesign -f -s - --entitlements "$ENT" "$APP"
}

# write the ad-hoc-safe entitlements: cs.* relaxations only. We DROP CDPR's
# application-identifier / team-identifier / developer.* entitlements — those are
# bound to CDPR's cert + provisioning profile, so on an ad-hoc signature AMFI denies
# exec and the game won't launch. disable-library-validation lets our dylib load; the
# jit/executable-memory ones let our native arm64 hook write its trampolines.
write_ents() (
  mkdir -p "$RED4" || return 1
  [ ! -d "$ENT" ] || return 1
  novo="$(mktemp "$RED4/.bwms-entitlements.XXXXXXXX")" || return 1
  trap 'rm -f "$novo"' EXIT
  cat > "$novo" <<'PLIST' || return 1
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>com.apple.security.cs.disable-library-validation</key><true/>
  <key>com.apple.security.cs.allow-dyld-environment-variables</key><true/>
  <key>com.apple.security.cs.allow-unsigned-executable-memory</key><true/>
  <key>com.apple.security.cs.disable-executable-page-protection</key><true/>
  <key>com.apple.security.cs.allow-jit</key><true/>
</dict>
</plist>
PLIST
  [ -s "$novo" ] && mv -f "$novo" "$ENT"
)

# archive/Mac/mod/BWMS-Mods/ is BWMS's own folder (the runtime mirrors Mods/ into it, and the game loads every .archive there), so it goes
# whole, by its exact path: rm -R does not follow links inside it, and a link in its place goes as a link, its target untouched. Anything
# else in archive/Mac/mod belongs to the user.
remover_pasta_nativa() {
  rm -rf "$GAME_DIR/archive/Mac/mod/BWMS-Mods"
}

# Remove the input redirect first so the game never points to a deleted cache.
remover_atalhos_do_bwms() {
  local ini="$GAME_DIR/engine/config/platform/mac/bwms-input.ini"
  local slot
  if [ -f "$ini" ] && [ "$(head -n 1 "$ini")" = '; BWMS input (generated)' ]; then
    rm -f "$ini" || return 1
  fi
  for slot in a b; do
    rm -f "$GAME_DIR/r6/cache/BWMS-Input/$slot/inputContexts.xml" "$GAME_DIR/r6/cache/BWMS-Input/$slot/inputUserMappings.xml" || return 1
    rmdir "$GAME_DIR/r6/cache/BWMS-Input/$slot" 2>/dev/null || true
  done
  rmdir "$GAME_DIR/r6/cache/BWMS-Input" 2>/dev/null || true
}

remover_scripts_do_bwms() {
  local scripts="$GAME_DIR/r6/scripts/blackwall-mods"
  if ! rm -rf "$scripts"; then
    echo "ERROR: could not remove BWMS scripts at $scripts. Check permissions and retry the restore."
    return 1
  fi
}

remover_arquivos_do_bwms() {
  local dicas="$GAME_DIR/r6/config/redsUserHints"
  if ! rm -f "$dicas/bwms-dicas.toml" "$dicas/bwms.toml"; then
    echo "ERROR: could not remove BWMS redscript hints at $dicas. Check permissions and retry the restore."
    return 1
  fi
  if ! remover_pasta_nativa; then
    echo "ERROR: could not remove BWMS archives. Check permissions and retry the restore."
    return 1
  fi
  if ! remover_atalhos_do_bwms; then
    echo "ERROR: could not remove BWMS input overrides. Check permissions and retry the restore."
    return 1
  fi
}

# Replace the resource seal only if it verifies against the current executable and bundle.
# Keep the displaced seal outside the bundle so codesign can verify the replacement.
repor_selo_da_loja() {
  local guarda tinha_selo=0
  [ -r "$BAK_SELO" ] || return 1
  guarda="$(mktemp -d "$RED4/.bwms-selo.XXXXXXXX")" || return 1
  if [ -e "$SELO" ]; then
    if ! cp -p "$SELO" "$guarda/anterior"; then
      rmdir "$guarda" 2>/dev/null || true
      return 1
    fi
    tinha_selo=1
  fi
  if mkdir -p "${SELO%/*}" && cp -p "$BAK_SELO" "$guarda/novo" && mv -f "$guarda/novo" "$SELO"; then
    if codesign --verify --strict "$APP" >/dev/null 2>&1; then
      rm -f "$guarda/anterior"
      rmdir "$guarda" 2>/dev/null || true
      return 0
    fi
    if [ "$tinha_selo" -eq 1 ]; then
      if ! mv -f "$guarda/anterior" "$SELO"; then
        echo "Could not put back the previous resource seal. It was kept at $guarda/anterior"
        return 1
      fi
    else
      rm -f "$SELO" || return 1
      rmdir "${SELO%/*}" 2>/dev/null || true
    fi
  fi
  rm -f "$guarda/novo" "$guarda/anterior"
  rmdir "$guarda" 2>/dev/null || true
  return 1
}

copiar_executavel_do_backup() {
  local tmp="$BIN.bwms-tmp"
  # O executável assinado pode estar protegido contra escrita no inode atual.
  if ! cp -p "$BAK" "$tmp" || ! chmod +x "$tmp" || ! mv -f "$tmp" "$BIN"; then
    rm -f "$tmp"
    return 1
  fi
}

# The game has already lost the BWMS load command. Keep its executable recoverable
# while trying the only backup pair that can restore the original signature.
repor_executavel_e_selo_verificado() {
  local guarda
  guarda="$(mktemp -d "$RED4/.bwms-executavel.XXXXXXXX")" || return 1
  if ! cp -cp "$BIN" "$guarda/anterior"; then
    rm -f "$guarda/anterior"
    rmdir "$guarda" 2>/dev/null || true
    return 1
  fi
  if copiar_executavel_do_backup && repor_selo_da_loja; then
    rm -f "$guarda/anterior"
    rmdir "$guarda" 2>/dev/null || true
    return 0
  fi
  if ! mv -f "$guarda/anterior" "$BIN"; then
    echo "Could not put back the previous executable. It was kept at $guarda/anterior."
    return 1
  fi
  rmdir "$guarda" 2>/dev/null || true
  return 1
}

# Restore both pieces of the signature. Older installations may only have the executable backup.
repor_original() {
  copiar_executavel_do_backup || return 1
  if repor_selo_da_loja; then
    REPOSTO=loja
    return 0
  fi
  write_ents || return 1
  xattr -cr "$APP" 2>/dev/null || true
  sign_app && codesign --verify --strict "$APP" || return 1
  REPOSTO=adhoc
}

cache_tem_bwms() {
  [ -f "$CACHE" ] && LC_ALL=C grep -aqF 'BwmsFireStart' "$CACHE"
}

cache_legivel() {
  [ -f "$1" ] && "$HELPER" check-script-cache "$1" >/dev/null 2>&1
}

hash_do_cache_da_build() {
  local perfil
  perfil="$("$HELPER" build-profile "$1")" || return $?
  perfil="${perfil##* }"
  [[ "$perfil" =~ ^[0-9a-f]{64}$ ]] || return 2
  printf '%s
' "$perfil"
}

cache_da_build() {
  local arquivo="$1" esperado="$2" soma
  [ -f "$arquivo" ] || return 1
  soma="$(shasum -a 256 < "$arquivo")" || return 1
  [ "${soma%% *}" = "$esperado" ]
}

cache_original_para() {
  local esperado arquivo
  esperado="$(hash_do_cache_da_build "$1")" || return 1
  for arquivo in "$CACHE.bwms-bak" "$CACHE.bk"; do
    if cache_da_build "$arquivo" "$esperado"; then
      printf '%s
' "$arquivo"
      return 0
    fi
  done
  return 1
}

copiar_atomicamente() {
  local tmp
  [ ! -d "$2" ] || return 1
  tmp="$(mktemp "${2%/*}/.bwms-arquivo.XXXXXXXX")" || return 1
  if cp -p "$1" "$tmp" && mv -f "$tmp" "$2"; then
    return 0
  fi
  rm -f "$tmp"
  return 1
}

# A failed compile on upgrade must not leave the previous BWMS bytecode
# paired with the new native runtime. Keep a readable third-party-only cache.
garantir_cache_sem_bwms() {
  local original esperado
  esperado="$(hash_do_cache_da_build "$BIN")" || { sem_cache_original; return 1; }
  if cache_da_build "$CACHE" "$esperado"; then
    return 0
  fi
  original="$(cache_original_para "$BIN")" || { sem_cache_original; return 1; }
  copiar_atomicamente "$original" "$CACHE"
}

sem_cache_original() {
  echo "The current redscript cache is missing, invalid or contains BWMS. No matching original cache was found."
  echo "Use Steam's Verify integrity or GOG Galaxy's Repair to restore the script cache for this build."
}

selecionar_cache_para_restauro() {
  local esperado estado=0
  cache_original=""
  esperado="$(hash_do_cache_da_build "$1")" || estado=$?
  if [ "$estado" = 0 ] && cache_da_build "$CACHE" "$esperado"; then
    return 0
  fi
  if [ "$estado" = 1 ] && ! cache_tem_bwms && cache_legivel "$CACHE"; then
    return 0
  fi
  if [ "$estado" != 0 ] || ! cache_original="$(cache_original_para "$1")"; then
    sem_cache_original
    return 1
  fi
}

# Older layouts left the BWMS library next to the executable. Keep this
# candidate recoverable and accept the move only if the existing seal verifies.
biblioteca_legada_do_bwms() {
  local detalhes
  [ -f "$LIB_APP_LEGADA" ] && [ ! -L "$LIB_APP_LEGADA" ] || return 1
  detalhes="$(codesign -dv --verbose=2 "$LIB_APP_LEGADA" 2>&1)" || return 1
  grep -Eq '^Identifier=libcp77_console(-[[:xdigit:]]{40})?$' <<< "$detalhes" &&
    grep -Fxq 'Signature=adhoc' <<< "$detalhes" &&
    codesign --verify --strict "$LIB_APP_LEGADA" >/dev/null 2>&1
}

# Keep the previous scripts, cache and signature until the restore succeeds.
restaurar_cache_e_scripts() (
  original="$1"
  scripts="$GAME_DIR/r6/scripts/blackwall-mods"
  repor_app="${2:-nao}"
  pronto=0
  cache_tocado=0
  app_tocado=0
  if [ "$repor_app" = nao ] && [ -z "$original" ]; then
    remover_scripts_do_bwms >&2
    return
  fi
  if [ "$repor_app" = nao ] && [ ! -e "$scripts" ] && [ ! -L "$scripts" ]; then
    copiar_atomicamente "$original" "$CACHE"
    return
  fi

  repor_arquivo_guardado() {
    [ ! -d "$2" ] || return 1
    if [ -e "$1" ] || [ -L "$1" ]; then
      mv -f "$1" "$2"
    else
      rm -f "$2"
    fi
  }

  guarda="$(mktemp -d "$GAME_DIR/r6/.bwms-restauro-scripts.XXXXXXXX")" || return 1
  trap '
    falhou=0
    if [ "$pronto" -eq 1 ]; then
      rm -rf "$guarda/scripts"
    else
      if [ -e "$guarda/libcp77_console.dylib" ]; then
        if [ -e "$LIB_APP_LEGADA" ] || [ -L "$LIB_APP_LEGADA" ] ||
            ! mv "$guarda/libcp77_console.dylib" "$LIB_APP_LEGADA"; then
          falhou=1
        fi
      fi
      if [ "$app_tocado" -eq 1 ]; then
        if [ -e "$guarda/executavel" ]; then
          mv -f "$guarda/executavel" "$BIN" || falhou=1
        fi
        if [ -e "$guarda/selo" ]; then
          mkdir -p "${SELO%/*}" || falhou=1
        fi
        repor_arquivo_guardado "$guarda/selo" "$SELO" || falhou=1
      fi
      if [ "$cache_tocado" -eq 1 ]; then
        repor_arquivo_guardado "$guarda/cache" "$CACHE" || falhou=1
      fi
      if [ -e "$guarda/scripts" ] || [ -L "$guarda/scripts" ]; then
        if [ -e "$scripts" ] || [ -L "$scripts" ] || ! mv "$guarda/scripts" "$scripts"; then
          falhou=1
        fi
      fi
    fi
    if [ "$falhou" -eq 0 ]; then
      # cp -p can copy an immutable flag from a cache that could not be replaced.
      if [ -e "$guarda/cache" ] || [ -L "$guarda/cache" ]; then
        chflags -h 0 "$guarda/cache" 2>/dev/null || true
      fi
      rm -f "$guarda/executavel" "$guarda/selo" "$guarda/cache"
      if [ ! -e "$guarda/libcp77_console.dylib" ]; then
        rmdir "$guarda" 2>/dev/null || true
      fi
    else
      echo "Could not fully put back the previous files. Recovery files were kept at $guarda." >&2
    fi
  ' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  trap 'exit 129' HUP

  if [ "$repor_app" != nao ]; then
    if [ "$repor_app" != selo ] && [ "$repor_app" != biblioteca-legada ]; then
      cp -cp "$BIN" "$guarda/executavel" || return 1
    fi
    if [ -e "$SELO" ]; then
      cp -p "$SELO" "$guarda/selo" || return 1
    fi
    if [ -n "$original" ] && { [ -e "$CACHE" ] || [ -L "$CACHE" ]; }; then
      { [ -f "$CACHE" ] || [ -L "$CACHE" ]; } && cp -pPR "$CACHE" "$guarda/cache" || return 1
    fi
  fi
  if [ -e "$scripts" ] || [ -L "$scripts" ]; then
    mv "$scripts" "$guarda/scripts" || return 1
  fi
  if [ -n "$original" ]; then
    [ "$repor_app" = nao ] || cache_tocado=1
    if ! copiar_atomicamente "$original" "$CACHE"; then
      cache_tocado=0
      return 1
    fi
  fi
  REPOSTO="$repor_app"
  if [ "$repor_app" != nao ]; then
    [ "$repor_app" = biblioteca-legada ] || app_tocado=1
    case "$repor_app" in
      biblioteca-legada)
        biblioteca_legada_do_bwms || return 2
        mv "$LIB_APP_LEGADA" "$guarda/libcp77_console.dylib" || return 2
        codesign --verify --strict "$APP" >/dev/null 2>&1 || return 2
        ;;
      injetado) repor_original >&2 || return 2 ;;
      selo) repor_selo_da_loja >&2 || return 2 ;;
      executavel-e-selo) repor_executavel_e_selo_verificado >&2 || return 2 ;;
      loja-disponivel)
        if repor_executavel_e_selo_verificado >&2; then
          REPOSTO=executavel-e-selo
        else
          codesign --verify --strict "$APP" >/dev/null 2>&1 || return 2
          REPOSTO=nao
        fi
        ;;
    esac
  fi
  pronto=1
  if [ "$REPOSTO" = biblioteca-legada ]; then
    printf 'The legacy BWMS library was kept outside the app at %s.\n' "$guarda/libcp77_console.dylib" >&2
  fi
  if [ "$repor_app" != nao ]; then
    printf '%s\n' "$REPOSTO"
  fi
)

assinatura_adhoc() {
  local detalhes
  detalhes="$(codesign -dv --verbose=2 "$APP" 2>&1)" || return 2
  grep -Fx 'Signature=adhoc' <<< "$detalhes" >/dev/null
}

# A re-sign changes the GOG 2.5.0 executable's SHA. Strip the signature from
# a temporary copy and clear __LINKEDIT.vmsize (0xb60), which still depends on
# the removed signature. Compare every other byte against the store binary.
# Return 2 if the comparison could not run.
executavel_gog_adhoc_verificado() (
  local guarda soma
  guarda="$(mktemp -d "$RED4/.bwms-verificar-executavel.XXXXXXXX")" || return 2
  trap 'rm -f "$guarda/executavel"; rmdir "$guarda" 2>/dev/null || true' EXIT
  cp -cp "$BIN" "$guarda/executavel" || return 2
  codesign --remove-signature "$guarda/executavel" >/dev/null 2>&1 || return 2
  dd if=/dev/zero of="$guarda/executavel" bs=8 seek=364 count=1 conv=notrunc 2>/dev/null || return 2
  soma="$(shasum -a 256 < "$guarda/executavel")" || return 2
  [ "${soma%% *}" = ff140c62fa6b74b45dfba8955df1428adeb212c17d842428df220ddf8a720ec9 ]
)

# An older restore can leave the unmodified GOG code signed ad-hoc. Keep the
# exact store executable and its saved seal when both executables match this build.
preservar_backup_gog_da_loja() {
  local soma
  [ "$LOJA_DO_EXECUTAVEL" = GOG ] && [ -f "$BAK" ] || return 1
  soma="$(shasum -a 256 < "$BAK")" || return 2
  [ "${soma%% *}" = "$SHA_EXECUTAVEL_GOG_250" ] || return 1
  assinatura_adhoc && executavel_gog_adhoc_verificado
}

# A parent may be a link to another installation or a shared mod directory.
# Resolve the closest existing directory before the restore changes any file.
validar_pastas_do_restauro() {
  local raiz relativa pasta real
  raiz="$(cd -P -- "$GAME_DIR" && pwd -P)" || return 1
  for relativa in \
    Cyberpunk2077.app/Contents/MacOS Cyberpunk2077.app/Contents/_CodeSignature \
    red4ext r6/cache/BWMS-Input/a r6/cache/BWMS-Input/b r6/scripts r6/config/redsUserHints \
    archive/Mac/mod engine/config/platform/mac; do
    pasta="$raiz/$relativa"
    while [ ! -e "$pasta" ] && [ ! -L "$pasta" ]; do
      pasta="${pasta%/*}"
    done
    real="$(cd -P -- "$pasta" 2>/dev/null && pwd -P)" || real=""
    case "$real/" in
      "$raiz/"*) ;;
      *)
        printf "Restore stopped before changing files: %s is outside the selected game folder or is inaccessible.\n" "$relativa"
        return 1 ;;
    esac
  done
  if [ -L "$ENT" ]; then
    echo "Restore stopped before changing files: red4ext/_bwms_entitlements.plist is a symbolic link."
    return 1
  fi
}

if [ "$MODE" = restore ]; then
  validar_pastas_do_restauro || exit 1
  [ -x "$HELPER" ] || { echo "bwms-helper is missing. Use the complete BWMS kit to verify the executable before restoring."; exit 1; }
  # A sobra de uma instalação interrompida também invalida o selo do bundle.
  if ! rm -f "$BIN.bwms-tmp"; then
    echo "Could not remove the temporary BWMS executable. Check the game folder's permissions and retry."
    exit 1
  fi
  # Keep the existing executable if its signature verifies. A backup can belong to an older build.
  if [ -x "$HELPER" ] && "$HELPER" info "$BIN" >/dev/null 2>&1 && ! "$HELPER" has "$BIN" libcp77_console.dylib; then
    binario_do_cache="$BIN"
    aceitar_backup_do_cache=nao
    corrigir_assinatura=nao
    cmp -s "$BAK" "$BIN" && aceitar_backup_do_cache=sim
    if ! codesign --verify --strict "$APP" >/dev/null 2>&1; then
      if biblioteca_legada_do_bwms; then
        corrigir_assinatura=biblioteca-legada
      elif [ "$aceitar_backup_do_cache" != sim ]; then
        [ -r "$BAK_SELO" ] && validar_backup_do_executavel || {
          echo "The app signature is invalid. Use Steam's Verify integrity or GOG Galaxy's Repair."
          exit 1
        }
        corrigir_assinatura=executavel-e-selo
        binario_do_cache="$BAK"
        aceitar_backup_do_cache=sim
      else
        corrigir_assinatura=selo
      fi
    elif assinatura_adhoc && [ -r "$BAK_SELO" ] && validar_backup_do_executavel >/dev/null 2>&1; then
      # An older restore left a valid ad-hoc signature; try the saved store pair.
      corrigir_assinatura=loja-disponivel
      binario_do_cache="$BAK"
      aceitar_backup_do_cache=sim
    elif [ "$aceitar_backup_do_cache" = nao ] &&
         { cache_tem_bwms || ! cache_legivel "$CACHE"; } &&
         assinatura_adhoc && validar_backup_do_executavel >/dev/null 2>&1 &&
         executavel_gog_adhoc_verificado; then
      # No saved seal. Use the original executable only to check the cache's
      # manifest hashes; keep the valid ad-hoc app in place.
      binario_do_cache="$BAK"
    fi
    selecionar_cache_para_restauro "$binario_do_cache" || exit 1
    corrigir_assinatura="$(restaurar_cache_e_scripts "$cache_original" "$corrigir_assinatura")"
    case $? in
      0) ;;
      2) echo "The app signature is invalid. Use Steam's Verify integrity or GOG Galaxy's Repair."; exit 1 ;;
      *) echo "Could not restore redscript files. Check the game folder's permissions and retry."; exit 1 ;;
    esac
    case "$corrigir_assinatura" in
      selo|executavel-e-selo) echo "Restored the original app signature from the backup." ;;
    esac
    [ -z "$cache_original" ] || echo "Restored the original redscript cache."
    remover_arquivos_do_bwms || exit 1
    if [ "$corrigir_assinatura" = executavel-e-selo ]; then
      echo "Restored the original executable and removed the BWMS scripts."
    else
      echo "The existing executable was kept and BWMS scripts were removed."
    fi
    if assinatura_adhoc; then
      echo "The app is signed ad-hoc. To recover the store signature, use Steam's Verify integrity or GOG Galaxy's Repair."
    fi
    exit 0
  fi
  validar_backup_do_executavel || exit 1
  selecionar_cache_para_restauro "$BAK" || exit 1
  # Keep the injected executable in place if its native declarations cannot be removed.
  if ! REPOSTO="$(restaurar_cache_e_scripts "$cache_original" injetado)"; then
    echo "Could not restore and verify the app. Check the game folder's permissions and retry, or repair the game through the launcher."
    exit 1
  fi
  remover_arquivos_do_bwms || exit 1
  if [ "$REPOSTO" = loja ]; then
    echo "Restored the original executable and bundle signature."
  else
    echo "Restored the executable. The app is signed ad-hoc."
    echo "To recover the store signature, use Steam's Verify integrity or GOG Galaxy's Repair."
  fi
  if [ -n "$cache_original" ]; then
    echo "Restored the original redscript cache."
  fi
  exit 0
fi

# Restore the original executable and a safe script cache. Used by the steps AFTER the binary has
# already been touched: until 2026-09-20 a failure there just exited, leaving the binary with the
# load command but a broken signature — the game would not open and the user had no idea why.
abortar_restaurando() {
  echo
  echo "$1"
  validar_backup_do_executavel || exit 1
  local cache_original
  selecionar_cache_para_restauro "$BAK" || exit 1
  if REPOSTO="$(restaurar_cache_e_scripts "$cache_original" injetado)"; then
    echo "  ROLLED BACK: restored the original executable."
    if [ -n "$cache_original" ]; then
      echo "  Restored the original redscript cache."
    fi
    if [ "$REPOSTO" = adhoc ]; then
      echo "  The app is signed ad-hoc. To recover the store signature, use Steam's Verify integrity or GOG Galaxy's Repair."
    fi
  else
    echo "  Could not restore and verify the app. Use Steam's Verify integrity or GOG Galaxy's Repair."
  fi
  exit 1
}

# Conferir o vanilla antes de modificar executável, assinatura ou scripts.
hash_cache_instalado="$(hash_do_cache_da_build "$BIN")" || { sem_cache_original; exit 1; }
if ! cache_da_build "$CACHE" "$hash_cache_instalado" && ! cache_original_para "$BIN" >/dev/null; then
  sem_cache_original
  exit 1
fi

# 0) remove quarantine from the KIT (anything downloaded gets com.apple.quarantine)
xattr -dr com.apple.quarantine "$HERE" 2>/dev/null || true

# 1) back up the original binary, OUTSIDE the bundle (in red4ext/)
mkdir -p "$RED4"
mkdir -p "$RED4/plugins"   # pasta de plugins Rust (opt-in; vazia por padrao = sem efeito)
# A store executable without our load command refreshes the backup after a repair or update.
if [ "$executavel_injetado" = nao ]; then
  estado_backup_gog=0
  preservar_backup_gog_da_loja || estado_backup_gog=$?
  case "$estado_backup_gog" in
    0) echo "[1/6] kept the original GOG backup -> $BAK" ;;
    1)
      cp "$BIN" "$BAK" || { echo "[1/6] Could not copy the original executable."; exit 1; }
      rm -f "$BAK_SELO" || exit 1
      if [ -f "$SELO" ] && ! cp "$SELO" "$BAK_SELO"; then
        echo "[1/6] Could not copy the original bundle seal."
        exit 1
      fi
      echo "[1/6] backup -> $BAK"
      ;;
    *)
      echo "[1/6] Could not verify the GOG executable. The saved backup was preserved."
      exit 1
      ;;
  esac
fi

# 2) write the ad-hoc-safe entitlements before replacing the runtime or executable.
if ! write_ents; then
  echo "[2/6] Could not write the BWMS signing entitlements. Check permissions and free space, then retry."
  exit 1
fi
echo "[2/6] entitlements set (ad-hoc-safe: cs.* only)"

# 3) place the dylib + mods into red4ext/
[ -f "$DYLIB_SRC" ] || { echo "[3/6] ERROR: libcp77_console.dylib not found"; exit 1; }
runtime="$RED4/libcp77_console.dylib"
temp_runtime="$(mktemp "$RED4/.bwms-runtime.XXXXXXXX")" || exit 1
if ! cp -p "$DYLIB_SRC" "$temp_runtime" || ! codesign -f -s - "$temp_runtime" ||
   ! codesign --verify --strict "$temp_runtime"; then
  rm -f "$temp_runtime"
  echo "[3/6] ERROR preparing the runtime dylib."
  exit 1
fi
xattr -d com.apple.quarantine "$temp_runtime" 2>/dev/null || true
if [ -d "$runtime" ] || ! garantir_cache_sem_bwms || ! mv -f "$temp_runtime" "$runtime"; then
  rm -f "$temp_runtime"
  echo "[3/6] ERROR replacing the runtime dylib safely."
  exit 1
fi
[ -d "$HERE/blackwall-mods" ] && cp -Rf "$HERE/blackwall-mods" "$RED4/"
# Which game record each record inherits from (the compiled TweakDB does not keep it): without it a mod's change to a game record does
# not reach the records derived from it.
[ -f "$HERE/bwms-heranca.yaml" ] && cp -f "$HERE/bwms-heranca.yaml" "$RED4/bwms-heranca.yaml"
# What BWMS does at boot. Written once, with the defaults and a comment per option — without this
# file nobody finds out the options exist: until 2026-09-20 the intro skip, the splash and the
# auto-continue all hung on HIDDEN dotfiles in the home folder that this installer never created,
# so a fresh install looked exactly like no mod at all.
if [ ! -f "$RED4/bwms.toml" ]; then
  cat > "$RED4/bwms.toml" <<'TOML'
# BWMS — what the mod does when the game starts.
# Delete a line to go back to its default; delete the file to go back to all of them.

# Skip the opening logos and the "PRESS SPACE" screen (the black loading screen stays — that part is disk streaming).
pular_intro = true

# Draw the BWMS screen over the black loading screen, with the progress bar.
splash = true

# Load your last save by itself, without going through the main menu (no save yet = the boot stops at the menu).
# In the game: Settings > BWMS Cheats > "Skip boot" (Off / To the menu / To gameplay).
continuar_automatico = true

# Console shortcut. Default: backtick or F1.
# atalho_terminal = "F8"
TOML
  echo "[3/6] bwms.toml written (boot options)"
fi
echo "[3/6] dylib + mods in red4ext/"

# 4) add the LC_LOAD_DYLIB to the binary (NATIVE helper — no otool/python = no CLT)
[ -x "$HELPER" ] || { echo "[4/6] ERROR: bwms-helper not found/executable"; exit 1; }
if "$HELPER" has "$BIN" libcp77_console.dylib; then
  echo "[4/6] already in the binary — ok (idempotent)"
else
  if ! "$HELPER" insert "$BIN" "$NEW_PATH"; then
    echo
    echo "[4/6] ERROR adding the load command."
    echo "  If it said 'Operation not permitted': macOS blocks writing INSIDE the .app"
    echo "  bundle (App Management protection). Grant your Terminal Full Disk Access, then"
    echo "  FULLY QUIT it (Cmd+Q, not just the window) and run this again:"
    echo "    System Settings > Privacy & Security > Full Disk Access > enable Terminal"
    echo "  (Common on GOG/re-launched copies — Steam's first bake happens before the lock.)"
    echo "  If it said 'no room in the header': use Steam 'Verify integrity' and retry."
    exit 1
  fi
  echo "[4/6] load command added"
fi

# 4b) VERIFY the load command actually landed BEFORE compiling any .reds (step 6). The .reds
#     declare `native func` resolved by the dylib's RTTI at boot; if the load command is missing
#     but the reds compile, the engine asserts on an unresolved native (EXC_BREAKPOINT) at boot
#     with a BLACK SCREEN and no log — the documented root cause of GOG "installed, won't open,
#     no log" reports. Abort here so that state can never be reached (binary stays vanilla-launchable).
if "$HELPER" has "$BIN" libcp77_console.dylib; then
  echo "[4b/6] load command verified present"
else
  echo "[4b/6] ERROR: the dylib load command is NOT in the binary after the insert step."
  echo "  Aborting BEFORE compiling the redscript cheats — compiling them without the dylib"
  echo "  loaded makes the game assert on an unresolved native and crash on boot (black screen,"
  echo "  no log). The binary is unchanged/vanilla-launchable. Fix the insert step (usually Full"
  echo "  Disk Access — see the message above) and run this installer again."
  exit 1
fi

# 5) re-sign the .app (re-seals the bundle w/ the modified binary + ad-hoc-safe entitlements).
#    Clear xattrs first: a launched app gets com.apple.provenance, which makes codesign
#    fail with "Operation not permitted".
xattr -cr "$APP" 2>/dev/null || true
sign_app || abortar_restaurando "[5/6] ERROR re-signing the app."
xattr -dr com.apple.quarantine "$BIN" "$APP" 2>/dev/null || true
# Belt-and-suspenders (2.3): the insert wrote the binary via a temp file + rename. If anything
# ever left it without the exec bit (a 0644 temp), launchd refuses to spawn it ("spawn failed",
# errno 111). Force +x and confirm it, unconditionally.
chmod +x "$BIN" 2>/dev/null || true
[ -x "$BIN" ] || abortar_restaurando "[5/6] ERROR: the game binary is not executable (chmod +x failed)."
# Check the app before compiling scripts that require its native library.
codesign --verify --strict "$APP" || abortar_restaurando "[5/6] ERROR verifying the app signature."
echo "[5/6] app signature verified"

# 5b) A 0.1.5 só põe mod no jogo pela pasta Mods/ e pelo mod.io: a biblioteca da 0.1.2–0.1.4 (BWMS/mods, BWMS/nexus) saiu. O helper leva
#     para Mods/<nome> cada mod que estava ligado nela (clone APFS, a origem fica; nome que já existe em Mods/ não é sobrescrito) e tira do
#     jogo o que ela pôs lá (.archive com o prefixo do BWMS em archive/Mac/content, r6/tweaks, r6/scripts) pela lista que ela gravou, nunca
#     por glob. Antes do passo 6: o scc compila r6/scripts sem as cópias da biblioteca, que a Mods/ agora traz. O resultado fica em
#     .cp77-mods/bwms-migracao-da-biblioteca.txt e entra no Mods/BWMS-RELATORIO.txt de cada abertura enquanto a pasta BWMS/ existir.
if [ -x "$HELPER" ]; then
  MIGRACAO="$("$HELPER" migrar "$GAME_DIR" 2>&1)"; RC_MIGRACAO=$?
  if [ -n "$MIGRACAO" ]; then
    echo "[5b/6] old BWMS library (BWMS/mods, BWMS/nexus) -> Mods folder:"
    printf '%s\n' "$MIGRACAO"
    [ "$RC_MIGRACAO" = 0 ] || echo "  Some items above need action; run this installer again after fixing them (the game works meanwhile)."
  fi
fi

# 6) redscript: deploy + compile the native Cheats tab (.reds). 0% Lua — the cheats are
#    redscript, not Lua. Non-fatal: a broken third-party .reds must not block the engine.
# ORDER MATTERS (2026-07-12): this runs LAST, only after the dylib is confirmed loadable.
# The .reds declare `native func` bound by our dylib's RTTI registration — if they compile
# while the dylib ISN'T in the binary (step 4 failed, e.g. missing Full Disk Access on GOG),
# the engine hits an unresolved-native assert and crashes on boot, before the main menu, with
# no visible error (confirmed by deliberately reproducing it: EXC_BREAKPOINT in the engine's
# native-function dispatcher, ~/Library/Logs/DiagnosticReports, nothing on screen). Doing this
# last means a step-4 failure leaves the game 100% vanilla and launchable — no orphaned natives.
# Portátil: acha o kit redscript (scc + .reds) ao lado do instalador (pacote) OU dentro
# do projeto (dev) — assim o install do DEV também compila os cheats (não fica tab morta).
REDS_SRC=""
for cand in "$HERE/redscript" "$HERE/dist/bwms-0.1.3/engine/redscript" "$HERE/dist/bwms-0.1.1/engine/redscript"; do
  [ -d "$cand/blackwall-mods" ] && [ -x "$cand/tools/scc" ] && REDS_SRC="$cand" && break
done
if [ -n "$REDS_SRC" ]; then
  DEST="$GAME_DIR/r6/scripts/blackwall-mods"
  mkdir -p "$DEST" || abortar_restaurando "[6/6] ERROR creating the BWMS redscript directory."
  # Files an earlier BWMS installed and this version no longer ships. The install copies file by file,
  # so without this list an old file stays behind on update: one of the files from
  # 0.1.3 declares the same `module Codeware.UI` classes as ponte-modulo-ui.reds, and no script
  # compiles while both are there. The list is explicit on purpose: other redscript mods may keep
  # their own files in this folder, and those are not ours to remove.
  for legado in \
      bwms-vector2-utils.reds \
      bwms-vector3-utils.reds \
      bwms-delaysystem-utils.reds \
      codeware-ui-customcontroller.reds \
      codeware-inkwidgethelper.reds \
      codeware-ui-popupbutton.reds \
      codeware-ui-inmenupopup.reds \
      codeware-ui-inmenupopupcontent.reds \
      codeware-ui-inmenupopupfooter.reds \
      codeware-ui-ingamepopup.reds \
      codeware-ui-ingamepopupheader.reds \
      codeware-ui-ingamepopupfooter.reds \
      codeware-ui-ingamepopupcontent.reds \
      codeware-ui-custompopup.reds \
      codeware-ui-buttons.reds \
      codeware-ui-buttonhintsex.reds \
      codeware-ui-buttonhintsmanager.reds \
      codeware-ui-textinput-caret.reds \
      codeware-ui-textinput-selection.reds \
      codeware-ui-textinput-textflow.reds \
      codeware-ui-textinput-textmeasurer.reds \
      codeware-ui-themecolors.reds \
      codeware-ui-virtualresolution.reds \
      codeware-inkwidgetref.reds \
      codeware-screenhelper.reds \
      codeware-player.reds \
      codeware-localization.reds \
      codeware-localization-package.reds \
      codeware-device-securitysystem.reds \
      bwms-module-scoped-probe.reds \
      bwms-puppetstate-mirror.reds \
      red4ext-scriptref-proof.reds \
      bwms-tppcam.reds \
      _bwms-variantlog-decl.reds \
      bwms-customization-apply.reds \
      bwms-transmog-apply.reds \
      codeware-igamesystem-vtdump.reds \
      codeware-igamesystem-hook-ongamerestored.reds \
      codeware-igamesystem-hook-onworldattached.reds \
      archivexl-35-fase.reds \
      archivexl-44-journal-hash.reds \
      archivexl-44-journal-arvore.reds \
      archivexl-44-mappin-cooked-count.reds \
      archivexl-47-customization-events.reds \
      archivexl-66-charactercustomizationhelper-haircolor.reds \
      archivexl-77-journalmanager-tracking.reds \
      archivexl-facade.reds \
      archivexl-puppetstate-armsdetect.reds \
      archivexl-puppetstatesystem.reds \
      callbacksystem-native.reds \
      codeware-100-inksystem-camadas.reds \
      codeware-100-inksystem-clipboard-longo.reds \
      codeware-100-inksystem-mundo.reds \
      codeware-115-textedit.reds \
      codeware-160-acessor.reds \
      codeware-17-resourceref.reds \
      codeware-17-resref-api.reds \
      codeware-20-security-reset.reds \
      codeware-39-onscreenentries.reds \
      codeware-44-traceresult-hit.reds \
      codeware-80-populationspawner.reds \
      codeware-80-spawner.reds \
      codeware-85-worldnode.reds \
      codeware-90-inkcomponent.reds \
      codeware-91-widget-fields.reds \
      codeware-96-worldwidget.reds \
      codeware-casts.reds \
      codeware-communitysystem.reds \
      codeware-communitywrapper.reds \
      codeware-componentwrapper.reds \
      codeware-depot-resref-ops.reds \
      codeware-districtresolver.reds \
      codeware-dynamicentityspec.reds \
      codeware-dynamicentitysystem.reds \
      codeware-enginetime.reds \
      codeware-entity-builder.reds \
      codeware-entitybuilderwrapper.reds \
      codeware-facade.reds \
      codeware-gameobject-addtag.reds \
      codeware-gameobject-tags.reds \
      codeware-inkcharacterevent.reds \
      codeware-inkcharactereventtype.reds \
      codeware-inklayerwrapper.reds \
      codeware-inksystem-clipboard.reds \
      codeware-inksystem-layers.reds \
      codeware-inkwidgetlibrary.reds \
      codeware-iplacedcomponent-worldtransform.reds \
      codeware-iserializable-postload.reds \
      codeware-jobqueue.reds \
      codeware-journalmanager.reds \
      codeware-localizationstring.reds \
      codeware-mappinsystem.reds \
      codeware-openworldtracker.reds \
      codeware-persistency-population.reds \
      codeware-playerspawnedhook.reds \
      codeware-questgraph.reds \
      codeware-quests-executenode.reds \
      codeware-reflection.reds \
      codeware-renderproxy.reds \
      codeware-resourcedepot.reds \
      codeware-resourcehelper.reds \
      codeware-resourcetoken.reds \
      codeware-scriptableservice-state.reds \
      codeware-scripting-stacktrace.reds \
      codeware-staticentityspec.reds \
      codeware-staticentitysystem.reds \
      codeware-systembyname.reds \
      codeware-targets-native.reds \
      codeware-ui-inkinputdisplaycontroller-fields.reds \
      codeware-ui-inkwidget-ext.reds \
      codeware-utils.reds \
      codeware-vehicleobject.reds \
      codeware-vehiclesystem.reds \
      codeware-visualcontroller.reds \
      codeware-visualcontrollercomponent.reds \
      codeware-wardrobesystem-forgetitem.reds \
      codeware-weathersystem.reds \
      codeware-widgetinputservice.reds \
      codeware-worldstatesystem-community.reds \
      codeware-worldstatesystem.reds \
      scriptableservice-native.reds \
      scriptabletweak-native.reds \
      tweakdbbatch.reds \
      tweakdbmanager.reds \
      tweakxl-facade.reds \
      tweakxl-scriptinterface.reds \
      ponte-codeware-ui.reds \
      bwms-mod-settings.reds \
      bwms-security-reset.reds \
      bwms-district.reds ; do
    if [ -f "$DEST/$legado" ]; then
      rm -f "$DEST/$legado" || abortar_restaurando "[6/6] ERROR removing legacy script: $legado"
      echo "  · removed (from a previous version): $legado"
    fi
  done
  for fonte in "$REDS_SRC/blackwall-mods/"*.reds; do
    alvo="$DEST/${fonte##*/}"
    if [ ! -f "$fonte" ] || ! copiar_atomicamente "$fonte" "$alvo"; then
      abortar_restaurando "[6/6] ERROR installing script: ${fonte##*/}"
    fi
  done
  # Compile-error hints for mods written for Windows (the script compiler reads r6/config/redsUserHints/*.toml).
  # Their name is bwms-dicas.toml; bwms.toml is the runtime config in red4ext/. A kit that still ships them as
  # bwms.toml installs under the new name too, and the legacy copy in the game goes away so the compiler never
  # reads the same hints twice.
  rm -f "$GAME_DIR/r6/config/redsUserHints/bwms.toml"
  for dicas in "$REDS_SRC/redsUserHints/bwms-dicas.toml" "$REDS_SRC/redsUserHints/bwms.toml" "$HERE/dist/redsUserHints/bwms-dicas.toml"; do
    [ -f "$dicas" ] && mkdir -p "$GAME_DIR/r6/config/redsUserHints" && cp -f "$dicas" "$GAME_DIR/r6/config/redsUserHints/bwms-dicas.toml" && break
  done
  # O SCC usa .bk como base da compilação. Validar a identidade do cache que ele vai receber.
  if ! cache_da_build "$CACHE" "$hash_cache_instalado"; then
    original="$(cache_original_para "$BIN")" || abortar_restaurando "Cache original incompatível com o executável."
    copiar_atomicamente "$original" "$CACHE" || abortar_restaurando "Falha ao preparar o cache original."
  fi
  if ! cache_da_build "$CACHE.bwms-bak" "$hash_cache_instalado"; then
    copiar_atomicamente "$CACHE" "$CACHE.bwms-bak" || abortar_restaurando "Falha ao guardar o cache original."
  fi
  if ! cache_da_build "$CACHE.bk" "$hash_cache_instalado"; then
    copiar_atomicamente "$CACHE" "$CACHE.bk" || abortar_restaurando "Falha ao preparar o backup do compilador."
  fi
  xattr -dr com.apple.quarantine "$REDS_SRC/tools/scc" "$REDS_SRC/tools/libscc_lib.dylib" 2>/dev/null || true
  # A `native func` declared in a .reds with no matching registration in the dylib makes the script
  # binder hit SIGTRAP at startup — the game closes with no message at all. That happens whenever the
  # two halves come from different versions (new .reds next to an old dylib, or the other way round).
  # Check it here, where it can still be fixed, instead of letting the user meet it as a silent crash.
  # The check is `bwms-helper natives`, the same one the release gate in dist/pack-bwms.sh runs: missing
  # names on stdout, exit 1 when any is missing, 2 when it could not check at all.
  faltando="$(BWMS_JOGO="$BIN" "$HELPER" natives "$RED4/libcp77_console.dylib" "$DEST")"
  case $? in
    0) ;;
    1)
      echo "[6/6] STOPPED: these natives are declared in the .reds but missing from the dylib:"
      printf '%s\n' "$faltando" | head -12 | sed 's/^/     /'
      echo "  The two halves are from different versions. Install the kit as a whole, or restore with:"
      echo "     $0 --restore \"$GAME_DIR\""
      abortar_restaurando "  The native declarations do not match the installed runtime." ;;
    *)
      echo "[6/6] STOPPED: the .reds could not be checked against the dylib (bwms-helper error above)."
      echo "  Use the bwms-helper that came with this installer: install the kit as a whole, or restore with:"
      echo "     $0 --restore \"$GAME_DIR\""
      abortar_restaurando "  The native declarations could not be verified." ;;
  esac
  # A dylib compila os scripts na abertura do jogo com o red4ext/scc (cp77-console, scripts/carregador.rs, scc). O scc e a
  # libscc_lib.dylib vão juntos para red4ext/ (o scc carrega a lib da própria pasta): a pasta do jogo fica, e o kit pode ser
  # apagado depois da instalação. O bwms-scc.txt guarda o caminho absoluto: o jogo não roda na pasta de onde o instalador foi chamado.
  if cp -f "$REDS_SRC/tools/scc" "$RED4/scc" && cp -f "$REDS_SRC/tools/libscc_lib.dylib" "$RED4/libscc_lib.dylib"; then
    xattr -d com.apple.quarantine "$RED4/scc" "$RED4/libscc_lib.dylib" 2>/dev/null || true
    printf '%s' "$(cd "$RED4" && pwd)/scc" > "$RED4/bwms-scc.txt"
  else
    echo "[6/6] WARNING: the script compiler was not copied to red4ext/ — .reds in the Mods folder will not compile when the game"
    echo "  starts. Free space on the game disk and run this installer again."
  fi
  if "$HELPER" compile-scripts "$GAME_DIR" "$REDS_SRC/tools/scc" >/dev/null; then
    echo "[6/6] redscript cheats compiled (Settings > BWMS Cheats)"
  elif [ -n "$terceiros" ]; then
    abortar_restaurando "[6/6] ERROR: compilation with the framework copies isolated failed."
  else
    garantir_cache_sem_bwms || abortar_restaurando "[6/6] ERROR recovering the script cache after a failed compile."
    echo "[6/6] WARNING: redscript compile failed. The game will use a cache without BWMS bytecode."
    echo "  See r6/logs for compiler errors. BWMS Cheats needs a successful compile."
  fi
else
  echo "[6/6] (no redscript in the kit — skipping the Cheats tab)"
fi

# Direct launches need the macOS preferences that avoid the reopen-windows
# prompt and App Nap. Apply them after the rollback points, to this store only.
if [ -n "$BUNDLE_ID" ]; then
  preferencias_gravadas=sim
  defaults write "$BUNDLE_ID" ApplePersistenceIgnoreState -bool YES 2>/dev/null || preferencias_gravadas=nao
  defaults write "$BUNDLE_ID" NSQuitAlwaysKeepsWindows -bool NO 2>/dev/null || preferencias_gravadas=nao
  defaults write "$BUNDLE_ID" NSAppSleepDisabled -bool YES 2>/dev/null || preferencias_gravadas=nao
  if [ "$preferencias_gravadas" = sim ]; then
    echo "macOS startup preferences updated for $BUNDLE_ID."
  else
    echo "Some macOS startup preferences could not be saved for $BUNDLE_ID."
  fi
fi

echo
echo "Engine done. If you Update the game OR use 'Verify integrity', run the installer again."
echo "Revert:  $0 --restore \"$GAME_DIR\""

# GOG-specific warning, right at the moment it matters most: Galaxy's own "verify/repair" or
# auto-update silently reverts this exact patch (same class of problem as Steam's Verify integrity,
# but Galaxy does it more eagerly/automatically) — surfaced here so a GOG user sees it immediately
# after a successful install, not just buried in the README. Boxed (2.9) so it's impossible to
# miss: Galaxy REMOVES the very dylib we inserted, so this cannot be prevented in code. Reuses the
# $BUNDLE_ID read once at the top.
case "$BUNDLE_ID" in
  *.gog)
    echo
    echo "  ##############################################################"
    echo "  ##  GOG GALAXY WILL UNDO THIS INSTALL — PLEASE READ  ##"
    echo "  ##############################################################"
    echo "  GOG Galaxy re-verifies goggame-*.hashdb every time you press Play"
    echo "  and after any update, and REPAIRS the baked game binary — which"
    echo "  DELETES the exact dylib this installer inserted. There is no way"
    echo "  to prevent that from our side. To keep bwms working, do ALL of:"
    echo "    - Launch Cyberpunk2077.app DIRECTLY (double-click it), NOT via Galaxy."
    echo "    - Galaxy > Cyberpunk 2077 > Manage installation > Configure >"
    echo "      turn OFF 'Automatic updates'."
    echo "    - NEVER use Galaxy's 'Verify / Repair' on this game."
    echo "  If Galaxy ever repairs the game, just run this installer again."
    echo "  ##############################################################"
    ;;
esac
