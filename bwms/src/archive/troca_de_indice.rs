use super::archive::{read_u64, Archive};
use bwms_primitives::rdar;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

struct Candidato(PathBuf);

impl Candidato {
    fn criar(pasta: &Path) -> io::Result<(Self, File)> {
        for tentativa in 0..128 {
            let caminho = pasta.join(format!(
                ".bwms-troca-{}-{tentativa}.tmp",
                std::process::id()
            ));
            match OpenOptions::new()
                .read(true)
                .write(true)
                .create_new(true)
                .open(&caminho)
            {
                Ok(arquivo) => return Ok((Self(caminho), arquivo)),
                Err(erro) if erro.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(erro) => return Err(erro),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "sem nome para a cópia temporária",
        ))
    }
}

impl Drop for Candidato {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Troca apenas chaves do índice. Os segmentos do arquivo e seus hashes continuam iguais.
pub(super) fn copiar_com_novas_chaves(
    ar: &Archive,
    saida: &Path,
    pares: [(u64, u64); 2],
    tpp_incompativel: bool,
) -> Result<Vec<u64>, String> {
    let entrada = &ar.path;
    if !entrada.metadata().is_ok_and(|m| m.is_file()) {
        return Err(format!(
            "{}: arquivo de entrada ausente ou inválido",
            entrada.display()
        ));
    }
    match fs::symlink_metadata(saida) {
        Ok(_) => return Err(format!("{}: o destino já existe", saida.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", saida.display())),
    }
    let mut origem = File::open(entrada).map_err(|e| format!("{}: {e}", entrada.display()))?;
    let metadata = origem.metadata().map_err(|e| e.to_string())?;
    if ar.header.version != 12 {
        return Err(format!(
            "formato RDAR {} não suportado para a troca de chaves",
            ar.header.version
        ));
    }
    if !ar.crc_ok {
        return Err("o checksum do índice do .archive é inválido".into());
    }
    let mut indice = vec![0; ar.header.index_size as usize];
    origem
        .seek(SeekFrom::Start(ar.header.index_position))
        .map_err(|e| e.to_string())?;
    origem.read_exact(&mut indice).map_err(|e| e.to_string())?;
    if read_u64(&indice, 8).map_err(|e| e.to_string())? != ar.crc {
        return Err("o índice mudou enquanto o .archive era lido".into());
    }
    let trocas = rdar::remapear_indice(&mut indice, pares, tpp_incompativel)?;
    let crc = read_u64(&indice, 8).map_err(|e| e.to_string())?;

    let pasta = saida
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let (candidato, mut arquivo) =
        Candidato::criar(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?;
    origem.rewind().map_err(|e| e.to_string())?;
    let tamanho = io::copy(&mut origem, &mut arquivo).map_err(|e| e.to_string())?;
    if tamanho != metadata.len()
        || origem
            .metadata()
            .map_err(|e| e.to_string())?
            .modified()
            .ok()
            != metadata.modified().ok()
    {
        return Err("a entrada foi alterada durante a cópia".into());
    }
    arquivo
        .seek(SeekFrom::Start(ar.header.index_position))
        .map_err(|e| e.to_string())?;
    arquivo.write_all(&indice).map_err(|e| e.to_string())?;
    arquivo.sync_all().map_err(|e| e.to_string())?;
    drop(arquivo);
    let verificado = Archive::open(&candidato.0).map_err(|e| e.to_string())?;
    if !verificado.crc_ok || verificado.crc != crc {
        return Err("a releitura do índice não conferiu".into());
    }
    // Atualização atômica e exclusiva: se outro processo criar a saída, ela permanece intacta.
    fs::hard_link(&candidato.0, saida).map_err(|e| format!("{}: {e}", saida.display()))?;
    Ok(trocas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::{cr2w, writer};

    #[test]
    fn remapeia_indice_sem_regravar_payload_nem_substituir_a_saida() {
        let (origem, mut arquivo) = Candidato::criar(&std::env::temp_dir()).unwrap();
        let saida = origem.0.with_extension("archive");
        let dados = cr2w::novo_c2d_array(&["x".into()], &[vec!["y".into()]]).unwrap();
        let bytes = writer::pack_uncompressed(&[(5, dados.clone()), (8, dados)]).unwrap();
        arquivo.write_all(&bytes).unwrap();
        drop(arquivo);
        let ar = Archive::open(&origem.0).unwrap();
        assert_eq!(
            copiar_com_novas_chaves(&ar, &saida, [(5, 9), (6, 10)], false).unwrap(),
            [9]
        );
        let _limpar_saida = Candidato(saida.clone());
        let novo = Archive::open(&saida).unwrap();
        let gravado = fs::read(&saida).unwrap();
        assert!(novo.crc_ok);
        assert_eq!(
            novo.entries.iter().map(|e| e.name_hash).collect::<Vec<_>>(),
            [8, 9]
        );
        let inicio_indice = novo.header.index_position as usize;
        assert_eq!(gravado[..inicio_indice], bytes[..inicio_indice]);
        assert_eq!(fs::read(&origem.0).unwrap(), bytes);
        assert!(copiar_com_novas_chaves(&ar, &saida, [(8, 9), (6, 10)], false).is_err());
        assert_eq!(fs::read(&saida).unwrap(), gravado);
    }
}
