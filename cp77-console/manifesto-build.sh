#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
acao=${1:?}
perfil=${2:?}
biblioteca=${3:-}
antes=${4:-}
case "$biblioteca" in /*|'') ;; *) biblioteca="$PWD/$biblioteca" ;; esac
cd "$(dirname "$0")/.."
case "$perfil" in
  publico) sufixo=-publico ;;
  release) sufixo= ;;
  *) echo "Perfil desconhecido." >&2; exit 8 ;;
esac
manifesto="cp77-console/target/manifesto-$perfil.sha256"
entradas() {
  find cp77-console/{src,Cargo.toml,Cargo.lock,build.rs,build-core.sh,manifesto-build.sh} \
    bwms-primitives/{src,Cargo.toml,Cargo.lock,examples/gerar_enderecos.rs,examples/resolver_em_outro_build.rs} \
    bwms-lua/{src,Cargo.toml,Cargo.lock} cp77-console/dados/{bwms-build-conhecida-steam251.txt,enderecos-gog-2.5.0-manuais.txt} \
    "cp77-console/dados/enderecos-steam-2.5.0$sufixo.bin" \
    "cp77-console/dados/enderecos-steam-2.5.1$sufixo.txt" \
    "cp77-console/dados/enderecos-gog-2.5.0$sufixo.txt" \
    ! -name .DS_Store ! -name '._*' ! -type d -print0 |
    sort -z | xargs -0 shasum -a 256
}
fontes=$(entradas) || { echo "Falha ao ler as entradas da build." >&2; exit 8; }
if [ "$acao" = entradas ]; then printf '%s\n' "$fontes"; exit 0; fi
[ -s "$biblioteca" ] || { echo "Biblioteca ausente ou vazia." >&2; exit 8; }
hash=$(shasum -a 256 < "$biblioteca")
registro=$(printf '%s\n%s  %s\n' "$fontes" "${hash%% *}" "libcp77_console-$perfil.dylib")
case "$acao" in
  gravar)
    [ "$antes" = "$fontes" ] || { echo "As entradas mudaram durante a compilação. Repita a build." >&2; exit 8; }
    temporario=$(mktemp "$manifesto.XXXXXXXX")
    printf '%s\n' "$registro" > "$temporario"
    mv "$temporario" "$manifesto" ;;
  conferir)
    if ! printf '%s\n' "$registro" | cmp -s - "$manifesto"; then
      echo "Manifesto $perfil ausente ou divergente. Refaça a build correspondente." >&2
      exit 8
    fi ;;
  *) exit 8 ;;
esac
