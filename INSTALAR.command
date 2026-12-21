#!/usr/bin/env bash
set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
MODE=install
if [ "${1:-}" = --restore ]; then
  MODE=restore
  shift
fi

if [ ! -f "$HERE/engine/bwms-install.sh" ] || { [ "$MODE" = install ] && [ ! -f "$HERE/engine/libcp77_console.dylib" ]; }; then
  echo
  echo "  This folder is the SOURCE CODE, not the installable package."
  echo
  echo "  You are most likely running this from a git clone or from GitHub's"
  echo "  \"Code -> Download ZIP\". That tree has no engine/ folder, no compiled"
  echo "  helper — those are build outputs, and binaries are not"
  echo "  kept in a source repository."
  echo
  echo "  Download the ready-made package instead:"
  echo "    the .zip attached to the latest release, under Releases on the"
  echo "    GitHub page, or the same file on Nexus Mods."
  echo
  echo "  Unzip it and double-click INSTALAR.command from INSIDE that folder."
  echo "  It contains engine/ and extras/ next to it, which is what this script needs."
  echo
  echo "  If you actually want to build from source, the README has the steps;"
  echo "  the build produces the runtime library."
  echo
  printf "  Press Enter to close this window. "; read -r _; exit 1
fi

xattr -dr com.apple.quarantine "$HERE" 2>/dev/null || true

clean_path(){
  local p="$1"
  p="${p//\\/}"               # remove backslash escapes (drag turns " " into "\ ")
  p="${p#\"}"; p="${p%\"}"    # strip surrounding double quotes
  p="${p#\'}"; p="${p%\'}"    # strip surrounding single quotes
  p="${p#"${p%%[![:space:]]*}"}"   # trim leading whitespace
  p="${p%"${p##*[![:space:]]}"}"   # trim trailing whitespace
  printf '%s' "$p"
}

GAME_EXECUTABLE="Cyberpunk2077.app/Contents/MacOS/Cyberpunk2077"
is_game(){ [ -f "$1/$GAME_EXECUTABLE" ]; }

resolve_game(){
  local cur; cur="$(clean_path "$1")"; cur="${cur%/}"
  local i
  for i in 1 2 3 4 5 6; do
    [ -n "$cur" ] || break
    if is_game "$cur"; then printf '%s' "$cur"; return 0; fi
    cur="$(dirname "$cur")"
    [ "$cur" = "/" ] && break
  done
  return 1
}

printf '\n  BWMS 0.1.5c\n\n'
printf '  Language — type a number, then press Enter:\n'
printf '    1) English  (default)\n'
printf '    2) Português\n'
printf '    3) 简体中文  (Simplified Chinese)\n'
printf '  > '
read -r LSEL
case "$LSEL" in
  2) LC=pt ;;
  3) LC=zh ;;
  *) LC=en ;;
esac

case "$LC" in
  pt)
    M_TITLE="BWMS 0.1.5c — beta"
    M_251="Steam 2.51, Steam 2.5.0 e GOG 2.5.0 no macOS. Faça backup dos saves antes de atualizar. Instale o núcleo e os scripts do mesmo ZIP. Comece sem mods e reative um por vez."
    M_NOTFOUND="Não achei o Cyberpunk 2077 automaticamente."
    M_DRAG="ARRASTE para esta janela o ícone 'Cyberpunk2077' do jogo (ou a pasta 'Cyberpunk 2077') e tecle Enter:"
    M_INVALID="Não reconheci como Cyberpunk 2077:"
    M_NEEDFOLDER="(arraste o ícone 'Cyberpunk2077' ou a pasta do jogo)."
    M_CLOSE="Tecle Enter para fechar."
    M_FOUND="Jogo encontrado:"
    M_SKIPPED_BUILD="Instalação ignorada na busca automática por falta de identificação de uma build compatível:"
    M_DONE="Instalação concluída."
    M_RESTORE_TITLE="Desinstalar BWMS"
    M_RESTORE_TARGET="Selecione a instalação do Cyberpunk 2077 que deseja restaurar."
    M_RESTORED="Restauração concluída."
    M_RESTORE_ERROR="A restauração falhou (código"
    M_INGAME='No jogo, use ` ou F1 para abrir o console e Configurações > Cheats BWMS para os cheats.'
    M_PROBLEM="A instalação encontrou um problema (código"
    M_SEEABOVE="Veja as mensagens acima."
    M_CLOSEWIN="Tecle Enter para fechar esta janela."
    ;;
  zh)
    M_TITLE="BWMS 0.1.5c — 测试版"
    M_251="适用于 macOS 上的 Steam 2.51、Steam 2.5.0 和 GOG 2.5.0。更新前请备份存档。请使用同一压缩包内的核心和脚本。建议首次启动时停用额外模组，之后逐个启用。"
    M_NOTFOUND="未能自动找到 Cyberpunk 2077。"
    M_DRAG="请把游戏的 'Cyberpunk2077' 图标（或 'Cyberpunk 2077' 文件夹）拖到此窗口，然后按回车："
    M_INVALID="无法识别为 Cyberpunk 2077："
    M_NEEDFOLDER="（请拖入 'Cyberpunk2077' 图标或游戏文件夹）。"
    M_CLOSE="按回车键关闭。"
    M_FOUND="已找到游戏："
    M_SKIPPED_BUILD="在自动搜索中跳过了无法识别为受支持版本的安装："
    M_DONE="安装完成。"
    M_RESTORE_TITLE="卸载 BWMS"
    M_RESTORE_TARGET="请选择要恢复的《赛博朋克 2077》安装。"
    M_RESTORED="恢复完成。"
    M_RESTORE_ERROR="恢复失败（代码"
    M_INGAME='在游戏中按 ` 或 F1 打开控制台。作弊选项位于设置 > BWMS 作弊。'
    M_PROBLEM="安装遇到问题（代码"
    M_SEEABOVE="请查看上方的信息。"
    M_CLOSEWIN="按回车键关闭此窗口。"
    ;;
  *)
    M_TITLE="BWMS 0.1.5c — beta"
    M_251="Steam 2.51, Steam 2.5.0 and GOG 2.5.0 on macOS. Back up your saves before updating. Install the core and scripts from the same ZIP. Start without mods and re-enable them one at a time."
    M_NOTFOUND="Couldn't find Cyberpunk 2077 automatically."
    M_DRAG="DRAG the game's 'Cyberpunk2077' icon (or the 'Cyberpunk 2077' folder) onto this window and press Enter:"
    M_INVALID="Didn't recognize that as Cyberpunk 2077:"
    M_NEEDFOLDER="(drag the 'Cyberpunk2077' icon or the game folder)."
    M_CLOSE="Press Enter to close."
    M_FOUND="Game found:"
    M_SKIPPED_BUILD="Automatic search skipped an installation that could not be identified as a supported build:"
    M_DONE="Installation completed."
    M_RESTORE_TITLE="Uninstall BWMS"
    M_RESTORE_TARGET="Select the Cyberpunk 2077 installation you want to restore."
    M_RESTORED="Restore completed."
    M_RESTORE_ERROR="Restore failed (exit code"
    M_INGAME='Use ` or F1 to open the console in game. Cheats are under Settings > BWMS Cheats.'
    M_PROBLEM="The install hit a problem (code"
    M_SEEABOVE="See the messages above."
    M_CLOSEWIN="Press Enter to close this window."
    ;;
esac

if [ "$MODE" = restore ]; then
  M_TITLE="$M_RESTORE_TITLE"
  M_DONE="$M_RESTORED"
  M_PROBLEM="$M_RESTORE_ERROR"
fi

echo "============================================"
echo "  $M_TITLE"
if [ "$MODE" != restore ]; then echo "  $M_251"; fi
echo "============================================"
echo

GAME=""
if [ "$#" -gt 0 ]; then
  DROPPED="$1"
  if is_game "$DROPPED"; then GAME="$DROPPED"; else GAME="$(resolve_game "$DROPPED")" || GAME=""; fi
elif [ "$MODE" = restore ]; then
  echo "$M_RESTORE_TARGET"
  echo "$M_DRAG"
  read -r DROPPED
  GAME="$(resolve_game "$DROPPED")" || GAME=""
else
  auto_helper="${BWMS_HELPER:-$HERE/engine/bwms-helper}"
  first_unverified=""
  for c in \
    "$HOME/Library/Application Support/Steam/steamapps/common/Cyberpunk 2077" \
    "$HOME/GOG Games/Cyberpunk 2077" \
    "/Applications/Cyberpunk 2077" \
    "/Users/Shared/Epic Games/Cyberpunk 2077" \
    "$HOME/Library/Application Support/Epic/Cyberpunk 2077" \
    "/Users/Shared/Epic Games/Cyberpunk2077" \
    "$HOME/Library/Application Support/Epic/Cyberpunk2077" \
    "$(cd "$HERE/.." 2>/dev/null && pwd)/Cyberpunk 2077" \
    "$(cd "$HERE/../.." 2>/dev/null && pwd)" ; do
    is_game "$c" || continue
    if [ -f "$auto_helper" ] && [ -x "$auto_helper" ] &&
       ! "$auto_helper" known-build "$c/$GAME_EXECUTABLE" >/dev/null 2>&1; then
      [ -n "$first_unverified" ] || first_unverified="$c"
      continue
    fi
    GAME="$c"
    break
  done

  if [ -z "$GAME" ]; then
    GAME="$first_unverified"
  elif [ -n "$first_unverified" ]; then
    echo "$M_SKIPPED_BUILD $first_unverified"
  fi
  if [ -z "$GAME" ]; then
    echo "$M_NOTFOUND"
    echo "$M_DRAG"
    read -r DROPPED
    GAME="$(resolve_game "$DROPPED")" || GAME=""
  fi
fi
if [ -z "$GAME" ] || ! is_game "$GAME"; then
  echo; echo "$M_INVALID ${DROPPED:-$GAME}"; echo "$M_NEEDFOLDER"
  read -r -p "$M_CLOSE "; exit 1
fi
echo "$M_FOUND $GAME"; echo

export BWMS_LANG="$LC"
if [ "$MODE" = restore ]; then
  bash "$HERE/engine/bwms-install.sh" --restore "$GAME"
else
  export BWMS_DYLIB_SRC="$HERE/engine/libcp77_console.dylib"
  bash "$HERE/engine/bwms-install.sh" "$GAME"
fi
EC=$?
echo
if [ $EC -eq 0 ]; then
  echo "$M_DONE"
  if [ "$MODE" = install ]; then echo "$M_INGAME"; fi
else
  echo "$M_PROBLEM $EC). $M_SEEABOVE"
fi
read -r -p "$M_CLOSEWIN " || true
exit "$EC"
