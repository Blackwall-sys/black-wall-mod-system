//! Os comandos de carga de um Mach-O de 64 bits (`<mach-o/loader.h>`), num andador só para os três leitores do projeto: o runtime acha
//! seções, segmentos e tabelas de símbolos do jogo por ele (`enderecos`, no arquivo e na imagem da memória), o instalador lê e grava o
//! `LC_LOAD_DYLIB` do executável do jogo (`bwms-helper`, em `bwms/src/bin/`) e o build alinha o string pool do dylib
//! (`fix-symtab-align`, em `cp77-console/src/bin/`). Sem `panic` e sem alocação: o andador roda no dylib público.

/// O primeiro u32 (little-endian) de um Mach-O de 64 bits thin.
pub const MH_MAGIC_64: u32 = 0xFEED_FACF;
/// `sizeof(struct mach_header_64)`: os comandos de carga começam logo depois do cabeçalho.
pub const TAMANHO_DO_CABECALHO: usize = 0x20;
pub const LC_SYMTAB: u32 = 0x2;
pub const LC_DYSYMTAB: u32 = 0xB;
pub const LC_LOAD_DYLIB: u32 = 0xC;
pub const LC_SEGMENT_64: u32 = 0x19;
const LC_UUID: u32 = 0x1B;
const LC_DYLD_INFO: u32 = 0x22;
const LC_DYLD_INFO_ONLY: u32 = 0x8000_0022;
const LC_DYLD_EXPORTS_TRIE: u32 = 0x8000_0033;
/// `cmd` + `cmdsize`: o menor comando de carga que o formato admite.
const MINIMO_DE_COMANDO: usize = 8;

/// u32 little-endian em `o`; `None` fora de `b`.
pub(crate) fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?))
}

/// Um comando de carga: onde ele começa no Mach-O, o `cmd` e o `cmdsize`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComandoDeCarga {
    pub offset: usize,
    pub cmd: u32,
    pub tamanho: usize,
}

/// Os comandos de carga na ordem do cabeçalho (ver [`comandos_de_carga`]).
#[derive(Clone, Debug)]
pub struct ComandosDeCarga<'a> {
    macho: &'a [u8],
    restantes: u32,
    offset: usize,
}

/// Os comandos de carga de um Mach-O de 64 bits thin: o arquivo, ou a imagem na memória a partir do cabeçalho. `None` sem os 32 bytes do
/// cabeçalho ou sem `MH_MAGIC_64`. O andador para no `ncmds`, no comando cujo `cmd`/`cmdsize` não cabe em `macho` e no `cmdsize` menor
/// que 8: o formato não tem comando assim (o dyld recusa o binário), e com 0 o andador não sairia do lugar. Depois do primeiro `None`,
/// continua `None`.
pub fn comandos_de_carga(macho: &[u8]) -> Option<ComandosDeCarga<'_>> {
    if macho.len() < TAMANHO_DO_CABECALHO || u32le(macho, 0)? != MH_MAGIC_64 {
        return None;
    }
    Some(ComandosDeCarga { macho, restantes: u32le(macho, 0x10)?, offset: TAMANHO_DO_CABECALHO })
}

/// Exportações usadas pelo dyld, inclusive em bibliotecas com a tabela de símbolos removida.
/// O resultado externo é `None` apenas quando não há comando de exportações.
pub(crate) fn exportacoes_do_dyld(macho: &[u8]) -> Option<Option<&[u8]>> {
    let mut comandos = comandos_de_carga(macho)?;
    let comando = comandos.clone().find(|c| c.cmd == LC_DYLD_EXPORTS_TRIE)
        .or_else(|| comandos.find(|c| matches!(c.cmd, LC_DYLD_INFO | LC_DYLD_INFO_ONLY)))?;
    Some((|| {
        let bytes = macho.get(comando.offset..comando.offset.checked_add(comando.tamanho)?)?;
        let campo = if comando.cmd == LC_DYLD_EXPORTS_TRIE { 8 } else { 40 };
        let inicio = u32le(bytes, campo)? as usize;
        let tamanho = u32le(bytes, campo + 4)? as usize;
        macho.get(inicio..inicio.checked_add(tamanho)?)
    })())
}

fn ler_uleb128(dados: &mut &[u8]) -> Option<usize> {
    let mut valor = 0;
    for deslocamento in (0..usize::BITS).step_by(7) {
        let (&byte, resto) = dados.split_first()?;
        *dados = resto;
        let parte = usize::from(byte & 0x7f);
        if parte > usize::MAX >> deslocamento {
            return None;
        }
        valor |= parte << deslocamento;
        if byte & 0x80 == 0 {
            return Some(valor);
        }
    }
    None
}

/// Busca um símbolo de código ou dados próprio da biblioteca. Cada aresta consome
/// parte do nome, de modo que um índice cíclico também termina em dados inválidos.
pub(crate) fn exportacao_propria(arvore: &[u8], mut nome: &[u8]) -> Option<bool> {
    const TIPOS_ESPECIAIS: usize = 0x03 | 0x08 | 0x10;
    let mut offset = 0;
    'nos: loop {
        let mut dados = arvore.get(offset..)?;
        let tamanho = ler_uleb128(&mut dados)?;
        let (mut terminal, dados) = dados.split_at_checked(tamanho)?;
        if nome.is_empty() {
            if terminal.is_empty() {
                return Some(false);
            }
            let flags = ler_uleb128(&mut terminal)?;
            return Some(flags & TIPOS_ESPECIAIS == 0 && ler_uleb128(&mut terminal).is_some_and(|a| a != 0));
        }
        let (&arestas, mut dados) = dados.split_first()?;
        for _ in 0..arestas {
            let fim = dados.iter().position(|&byte| byte == 0)?;
            if fim == 0 {
                return None;
            }
            let aresta = &dados[..fim];
            dados = &dados[fim + 1..];
            let destino = ler_uleb128(&mut dados)?;
            if let Some(resto) = nome.strip_prefix(aresta) {
                nome = resto;
                offset = destino;
                continue 'nos;
            }
        }
        return Some(false);
    }
}

impl Iterator for ComandosDeCarga<'_> {
    type Item = ComandoDeCarga;

    fn next(&mut self) -> Option<ComandoDeCarga> {
        if self.restantes == 0 {
            return None;
        }
        let cmd = u32le(self.macho, self.offset)?;
        let tamanho = u32le(self.macho, self.offset.checked_add(4)?)? as usize;
        if tamanho < MINIMO_DE_COMANDO {
            return None;
        }
        let comando = ComandoDeCarga { offset: self.offset, cmd, tamanho };
        self.restantes -= 1;
        self.offset = self.offset.saturating_add(tamanho);
        Some(comando)
    }
}

/// UUID de um executável arm64, acompanhado do subtipo da CPU. Assinar ou inserir a
/// dylib altera o arquivo, mas preserva o UUID atribuído pelo linker.
pub fn identidade_do_executavel(macho: &[u8]) -> Option<(u32, [u8; 16])> {
    const CPU_TYPE_ARM64: u32 = 0x0100_000C;
    const MH_EXECUTE: u32 = 2;
    if u32le(macho, 4)? != CPU_TYPE_ARM64 || u32le(macho, 12)? != MH_EXECUTE {
        return None;
    }
    let fim = TAMANHO_DO_CABECALHO.checked_add(u32le(macho, 20)? as usize)?;
    let macho = macho.get(..fim)?;
    let mut uuid = None;
    let mut lidos = 0;
    let mut proximo = TAMANHO_DO_CABECALHO;
    for comando in comandos_de_carga(macho)? {
        proximo = comando.offset.checked_add(comando.tamanho)?;
        if proximo > fim {
            return None;
        }
        lidos += 1;
        if comando.cmd == LC_UUID {
            if comando.tamanho != 24 || uuid.is_some() {
                return None;
            }
            uuid = Some(macho.get(comando.offset + 8..proximo)?.try_into().ok()?);
        }
    }
    if proximo != fim || lidos != u32le(macho, 16)? {
        return None;
    }
    Some((u32le(macho, 8)?, uuid.filter(|u| *u != [0; 16])?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildConhecida {
    Steam,
    Gog,
    Steam251,
}

impl BuildConhecida {
    pub const TODAS: [Self; 3] = [Self::Steam, Self::Gog, Self::Steam251];

    pub fn versao(self) -> &'static str {
        match self {
            Self::Steam | Self::Gog => "2.5.0",
            Self::Steam251 => "2.5.1",
        }
    }

    pub fn loja(self) -> &'static str {
        match self {
            Self::Steam | Self::Steam251 => "Steam",
            Self::Gog => "GOG",
        }
    }

    pub fn sha256_cache_original(self) -> [u8; 32] {
        match self {
            Self::Steam | Self::Gog => [
                0x7a, 0x5a, 0x79, 0x8f, 0xe8, 0x8c, 0x5e, 0x4a, 0xfd, 0x64, 0xb9, 0x1e, 0x26, 0x5d, 0xec, 0xcd,
                0x09, 0x1c, 0x2c, 0x5c, 0x94, 0x24, 0x10, 0x03, 0xa1, 0x1a, 0xbb, 0xd7, 0x0f, 0xb6, 0x78, 0x5c,
            ],
            Self::Steam251 => [
                0x09, 0xc2, 0xdc, 0x05, 0xcc, 0x6b, 0xde, 0x0e, 0x29, 0x39, 0x3d, 0x5b, 0x1c, 0xb1, 0xe2, 0x2e,
                0x74, 0x84, 0xa2, 0x07, 0x27, 0xab, 0x58, 0x12, 0x57, 0x97, 0xf4, 0xcc, 0x73, 0x57, 0x01, 0xeb,
            ],
        }
    }
}

/// Identidades arm64 medidas para cada build do Cyberpunk 2077.
pub fn build_conhecida((subtipo, uuid): (u32, [u8; 16])) -> Option<BuildConhecida> {
    match (subtipo, u128::from_be_bytes(uuid)) {
        (0, 0x7D7382D0_EADD_36F0_BA1C_CEBEC1D5BEBC) => Some(BuildConhecida::Steam),
        (0, 0x1DFA005C_ED12_306F_B349_67BE555F2F72) => Some(BuildConhecida::Gog),
        (0, 0x2646BB61_7EAA_38DA_953B_95DEBEFAD5C4) => Some(BuildConhecida::Steam251),
        _ => None,
    }
}

/// Mach-O de teste: cabeçalho de 64 bits (`ncmds` = quantos comandos foram passados) e os comandos `(cmd, corpo)` em sequência, cada um com
/// `cmdsize` = 8 + o corpo. O `enderecos` usa o mesmo nos testes dele.
#[cfg(test)]
pub(crate) fn macho_de_teste(comandos: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let tamanhos: usize = comandos.iter().map(|(_, corpo)| 8 + corpo.len()).sum();
    let mut m = Vec::new();
    for v in [MH_MAGIC_64, 0x0100_000C, 0, 6, comandos.len() as u32, tamanhos as u32, 0, 0] {
        m.extend_from_slice(&v.to_le_bytes());
    }
    for (cmd, corpo) in comandos {
        m.extend_from_slice(&cmd.to_le_bytes());
        m.extend_from_slice(&(8 + corpo.len() as u32).to_le_bytes());
        m.extend_from_slice(corpo);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lista(m: &[u8]) -> Vec<(usize, u32, usize)> {
        comandos_de_carga(m).expect("Mach-O").map(|c| (c.offset, c.cmd, c.tamanho)).collect()
    }

    fn com_cmdsize(mut m: Vec<u8>, offset: usize, cmdsize: u32) -> Vec<u8> {
        m[offset + 4..offset + 8].copy_from_slice(&cmdsize.to_le_bytes());
        m
    }

    #[test]
    fn exportacoes_do_dyld_distinguem_simbolo_proprio_de_reexportado() {
        // Aresta "_api" para o segundo nó, seguido pelos dados do símbolo.
        let mut arvore = *b"\0\x01_api\0\x08\x02\0\x20\0";
        assert_eq!(exportacao_propria(&arvore, b"_api"), Some(true));
        assert_eq!(exportacao_propria(&arvore, b"_ap"), Some(false));
        assert_eq!(exportacao_propria(&arvore, b"_api_extra"), Some(false));
        arvore[9] = 0x08;
        assert_eq!(exportacao_propria(&arvore, b"_api"), Some(false));
        arvore[7] = 0xff;
        assert_eq!(exportacao_propria(&arvore, b"_api"), None);
        assert_eq!(exportacao_propria(&[0; 0], b"_api"), None);
    }

    #[test]
    fn anda_pelos_comandos_na_ordem() {
        let m = macho_de_teste(&[(LC_SEGMENT_64, vec![0; 64]), (LC_SYMTAB, vec![0; 16]), (LC_LOAD_DYLIB, vec![0; 24])]);
        assert_eq!(lista(&m), vec![(0x20, LC_SEGMENT_64, 72), (0x68, LC_SYMTAB, 24), (0x80, LC_LOAD_DYLIB, 32)]);
    }

    #[test]
    fn identidade_do_executavel_ignora_comando_de_dylib_e_requer_uuid_valido() {
        let exe = |comandos: &[(u32, Vec<u8>)]| {
            let mut m = macho_de_teste(comandos);
            m[12..16].copy_from_slice(&2u32.to_le_bytes());
            m
        };
        let comando_uuid = (LC_UUID, vec![4; 16]);
        let loja = exe(std::slice::from_ref(&comando_uuid));
        let modificado = exe(&[comando_uuid.clone(), (LC_LOAD_DYLIB, vec![0; 16])]);
        assert_eq!(identidade_do_executavel(&loja), Some((0, [4; 16])));
        assert_eq!(identidade_do_executavel(&loja), identidade_do_executavel(&modificado));
        assert_ne!(identidade_do_executavel(&exe(&[(LC_UUID, vec![5; 16])])), identidade_do_executavel(&loja));
        assert_eq!(identidade_do_executavel(&exe(&[comando_uuid.clone(), comando_uuid])), None);
        assert_eq!(identidade_do_executavel(&exe(&[(LC_UUID, vec![0; 16])])), None);
        assert_eq!(identidade_do_executavel(&modificado[..modificado.len() - 1]), None);
    }

    #[test]
    fn build_conhecida_exige_uuid_e_subtipo_da_loja() {
        let steam = 0x7D7382D0_EADD_36F0_BA1C_CEBEC1D5BEBCu128.to_be_bytes();
        let gog = 0x1DFA005C_ED12_306F_B349_67BE555F2F72u128.to_be_bytes();
        let steam_231 = 0xA6656ADC_FBE2_36A4_9B9D_B4A9DE645089u128.to_be_bytes();
        assert_eq!(build_conhecida((0, steam)), Some(BuildConhecida::Steam));
        assert_eq!(build_conhecida((0, gog)), Some(BuildConhecida::Gog));
        assert_eq!(build_conhecida((0, steam_231)), None);
        assert_eq!(build_conhecida((2, steam)), None);
    }

    #[test]
    fn para_no_ncmds() {
        let mut m = macho_de_teste(&[(LC_SYMTAB, vec![0; 16]), (LC_DYSYMTAB, vec![0; 72]), (LC_LOAD_DYLIB, vec![0; 24])]);
        m[0x10..0x14].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(lista(&m), vec![(0x20, LC_SYMTAB, 24), (0x38, LC_DYSYMTAB, 80)]);
        m[0x10..0x14].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(lista(&m), vec![]);
    }

    #[test]
    fn para_no_comando_que_nao_cabe() {
        let m = macho_de_teste(&[(LC_SYMTAB, vec![0; 16]), (LC_LOAD_DYLIB, vec![0; 24])]);
        // O 2º comando começa em 0x38: com 7 bytes dele o cmdsize não cabe; com 8 cabe, mesmo sem o corpo.
        assert_eq!(lista(&m[..0x38 + 7]), vec![(0x20, LC_SYMTAB, 24)]);
        assert_eq!(lista(&m[..0x38 + 8]), vec![(0x20, LC_SYMTAB, 24), (0x38, LC_LOAD_DYLIB, 32)]);
        assert_eq!(lista(&m[..0x20]), vec![]);
    }

    #[test]
    fn para_no_cmdsize_menor_que_8_e_continua_parado() {
        let m = macho_de_teste(&[(LC_SYMTAB, vec![0; 16]), (LC_LOAD_DYLIB, vec![0; 24]), (LC_DYSYMTAB, vec![0; 72])]);
        for cmdsize in [0, 4, 7] {
            let torto = com_cmdsize(m.clone(), 0x38, cmdsize);
            let mut andador = comandos_de_carga(&torto).expect("Mach-O");
            assert_eq!(andador.next().map(|c| c.offset), Some(0x20), "cmdsize {cmdsize}");
            assert_eq!(andador.next(), None, "cmdsize {cmdsize}");
            assert_eq!(andador.next(), None, "cmdsize {cmdsize}");
        }
        // 8 é o mínimo e passa; o próximo cai em 0x40, no corpo zerado do 2º (cmdsize 0), e o andador para ali.
        assert_eq!(lista(&com_cmdsize(m, 0x38, 8)), vec![(0x20, LC_SYMTAB, 24), (0x38, LC_LOAD_DYLIB, 8)]);
    }

    #[test]
    fn so_mach_o_de_64_bits_thin() {
        let m = macho_de_teste(&[]);
        assert_eq!(lista(&m), vec![]);
        assert!(comandos_de_carga(&m[..0x1F]).is_none());
        assert!(comandos_de_carga(&[]).is_none());
        // 32 bits, big-endian e universal
        for magic in [0xFEED_FACEu32, 0xCFFA_EDFE, 0xBEBA_FECA] {
            let mut outro = m.clone();
            outro[..4].copy_from_slice(&magic.to_le_bytes());
            assert!(comandos_de_carga(&outro).is_none(), "{magic:#x}");
        }
    }

    /// Um binário que o linker gerou: o executável deste teste. O andador passa por todos os `ncmds`, eles somam o `sizeofcmds` e o
    /// `__TEXT`, o `__LINKEDIT` e o `LC_SYMTAB` estão entre eles.
    #[cfg(target_os = "macos")]
    #[test]
    fn anda_pelo_executavel_do_proprio_teste() {
        let exe = std::fs::read(std::env::current_exe().expect("caminho do teste")).expect("leitura do teste");
        let (ncmds, sizeofcmds) = (u32le(&exe, 0x10).expect("ncmds") as usize, u32le(&exe, 0x14).expect("sizeofcmds") as usize);
        let comandos: Vec<ComandoDeCarga> = comandos_de_carga(&exe).expect("Mach-O de 64 bits").collect();
        assert_eq!(comandos.len(), ncmds);
        assert_eq!(comandos.iter().map(|c| c.tamanho).sum::<usize>(), sizeofcmds);
        let segmento = |nome: &[u8]| comandos.iter().any(|c| c.cmd == LC_SEGMENT_64 && exe[c.offset + 8..c.offset + 24].starts_with(nome));
        assert!(segmento(b"__TEXT\0") && segmento(b"__LINKEDIT\0"));
        assert_eq!(comandos.iter().filter(|c| c.cmd == LC_SYMTAB).count(), 1);
    }
}
