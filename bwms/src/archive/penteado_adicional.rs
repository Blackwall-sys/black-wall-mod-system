//! Gera a descrição de um penteado adicional para recursos .app do autor do mod.

use super::{archive::Archive, cr2w, extract, troca_de_indice, writer};
use bwms_primitives::json::{self, Valor};
use bwms_primitives::slots_cabelo::{self, Corpo};
use std::fs;
use std::path::Path;

const USO: &str = "uso: bwms archive criar-penteado <manifesto.json> <pasta-nova>";
const RAIZ: &str = "gameuiCharacterCustomizationInfoResource";
const SWITCHER: &str = "gameuiSwitcherInfo";
const APP: &str = "gameuiAppearanceInfo";

struct Penteado<'a> {
    id: &'a str,
    corpo: &'a str,
    rotulo: &'a str,
    tpp: &'a str,
    fpp: &'a str,
    cores: Vec<&'a str>,
    aparencia_fpp: &'a str,
}

fn nome_valido(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s != "None"
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn ler(v: &Valor) -> Result<Penteado<'_>, String> {
    let campo = |nome| match v.campo(nome) {
        Some(Valor::Texto(s)) => Some(s.as_str()),
        _ => None,
    };
    let id = campo("id")
        .filter(|s| nome_valido(s) && s.len() <= 48)
        .ok_or("id inválido")?;
    let corpo = campo("body")
        .filter(|s| matches!(*s, "female" | "male"))
        .ok_or("body deve ser female ou male")?;
    let caminho = |chave| {
        campo(chave).filter(|s| {
            s.len() > 4
                && s.len() <= 216
                && !s.contains(['\0', '\r', '\n', '|'])
                && s.get(s.len() - 4..)
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(".app"))
        })
    };
    let tpp = caminho("thirdPerson").ok_or("thirdPerson precisa apontar para um .app")?;
    let fpp = caminho("firstPerson").ok_or("firstPerson precisa apontar para um .app")?;
    let rotulo = campo("label").unwrap_or(id);
    if rotulo.trim().is_empty()
        || rotulo.len() > 96
        || rotulo.chars().any(|c| c.is_control() || c.len_utf16() != 1)
    {
        return Err("label inválido".into());
    }
    let Some(Valor::Lista(cores)) = v.campo("appearances") else {
        return Err("appearances precisa listar os nomes no .app de terceira pessoa".into());
    };
    let mut chaves = std::collections::HashSet::new();
    let cores = cores
        .iter()
        .map(|v| match v {
            Valor::Texto(s) if nome_valido(s) && chaves.insert(s) => Ok(s.as_str()),
            _ => Err("appearance inválida ou repetida"),
        })
        .collect::<Result<Vec<_>, _>>()?;
    if cores.is_empty() || cores.len() > 4096 {
        return Err("appearances precisa ter de 1 a 4096 entradas".into());
    }
    let aparencia_fpp = campo("firstPersonAppearance").unwrap_or("default");
    if !nome_valido(aparencia_fpp) {
        return Err("firstPersonAppearance inválida".into());
    }
    Ok(Penteado {
        id,
        corpo,
        rotulo,
        tpp,
        fpp,
        cores,
        aparencia_fpp,
    })
}

fn gerar(p: &Penteado<'_>) -> Result<Vec<u8>, String> {
    use cr2w::{write_chunk_fields, write_red_string, Cr2wField};
    let tpp_nome = format!("bwms_hair_{}_tpp", p.id);
    let fpp_nome = format!("bwms_hair_{}_fpp", p.id);
    let mut names = vec![
        "",
        RAIZ,
        "cookingPlatform",
        "ECookingPlatform",
        "PLATFORM_Mac",
        "headCustomizationOptions",
        "array:handle:gameuiCharacterCustomizationInfo",
        SWITCHER,
        "name",
        "CName",
        "hairstyle",
        "hairstyle_cyberware",
        "options",
        "array:gameuiSwitcherOption",
        "names",
        "array:CName",
        "localizedName",
        "String",
        APP,
        "uiSlot",
        "hair_color",
        "hair_color_fpp",
        "resource",
        "raRef:appearanceAppearanceResource",
        "definitions",
        "array:gameuiIndexedAppearanceDefinition",
        "index",
        "Int32",
        "link",
        "hairstyle color",
        "linkController",
        "Bool",
        "hidden",
        "enabled",
        &tpp_nome,
        &fpp_nome,
    ];
    for name in p
        .cores
        .iter()
        .copied()
        .chain(std::iter::once(p.aparencia_fpp))
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let idx_of = |n: &str| names.iter().position(|&item| item == n).map(|i| i as u16);
    let field = |name: &str, red_type: &str, value: Vec<u8>| Cr2wField {
        name: name.into(),
        red_type: red_type.into(),
        value,
    };
    let cname = |name: &str| {
        idx_of(name)
            .ok_or_else(|| format!("nome ausente: {name}"))
            .map(|i| i.to_le_bytes().to_vec())
    };
    let lista = |count: u32, itens: &[u8]| [count.to_le_bytes().as_slice(), itens].concat();
    let nomes_dos_apps = lista(2, &[cname(&tpp_nome)?, cname(&fpp_nome)?].concat());
    let escolha = write_chunk_fields(
        &[
            field("names", "array:CName", nomes_dos_apps),
            field(
                "localizedName",
                "String",
                write_red_string(&format!("{} [{}]", p.rotulo, p.id)),
            ),
        ],
        &[],
        &idx_of,
        true,
    )?;
    let chars = |variante| {
        write_chunk_fields(
            &[
                field("name", "CName", cname(variante)?),
                field("options", "array:gameuiSwitcherOption", lista(1, &escolha)),
            ],
            &[],
            &idx_of,
            true,
        )
    };
    let app = |nome: &str, slot: &str, import: u16, cores: &[&str], oculto: bool| {
        let mut definicoes = Vec::new();
        for (i, cor) in cores.iter().enumerate() {
            definicoes.extend(write_chunk_fields(
                &[
                    field("index", "Int32", (i as i32).to_le_bytes().to_vec()),
                    field("name", "CName", cname(cor)?),
                ],
                &[],
                &idx_of,
                true,
            )?);
        }
        let mut campos = vec![
            field("name", "CName", cname(nome)?),
            field("uiSlot", "CName", cname(slot)?),
            field("enabled", "Bool", vec![0]),
            field(
                "resource",
                "raRef:appearanceAppearanceResource",
                import.to_le_bytes().to_vec(),
            ),
            field(
                "definitions",
                "array:gameuiIndexedAppearanceDefinition",
                lista(cores.len() as u32, &definicoes),
            ),
        ];
        if oculto {
            campos.push(field("hidden", "Bool", vec![1]));
        } else {
            campos.push(field("link", "CName", cname("hairstyle color")?));
            campos.push(field("linkController", "Bool", vec![1]));
        }
        write_chunk_fields(&campos, &[], &idx_of, true)
    };
    let handles: Vec<_> = (2..=5u32).flat_map(u32::to_le_bytes).collect();
    let raiz = write_chunk_fields(
        &[
            field(
                "cookingPlatform",
                "ECookingPlatform",
                cname("PLATFORM_Mac")?,
            ),
            field(
                "headCustomizationOptions",
                "array:handle:gameuiCharacterCustomizationInfo",
                lista(4, &handles),
            ),
        ],
        &[],
        &idx_of,
        true,
    )?;
    cr2w::novo_recurso_sem_buffers(
        &names,
        &[p.tpp, p.fpp],
        &[
            (RAIZ, raiz),
            (SWITCHER, chars("hairstyle")?),
            (SWITCHER, chars("hairstyle_cyberware")?),
            (APP, app(&tpp_nome, "hair_color", 1, &p.cores, false)?),
            (
                APP,
                app(&fpp_nome, "hair_color_fpp", 2, &[p.aparencia_fpp], true)?,
            ),
        ],
    )
}

pub(super) fn executar(args: &[String]) -> Result<(), String> {
    let [manifesto, destino] = args else {
        return Err(USO.into());
    };
    let src = fs::read_to_string(manifesto).map_err(|e| format!("{manifesto}: {e}"))?;
    let valor = json::ler(&src)?;
    let p = ler(&valor)?;
    publicar(&p, Path::new(destino), None)?;
    println!("Penteado adicional criado em {destino}. Mantenha os .app referenciados no mod.");
    Ok(())
}

struct Replacer<'a> {
    terceira: &'a Archive,
    primeira_separada: Option<&'a Archive>,
    chaves: [u64; 2],
}

fn publicar(p: &Penteado<'_>, saida: &Path, origem: Option<Replacer<'_>>) -> Result<(), String> {
    use bwms_primitives::resource_path_hash;
    let recurso = format!(r"mod\bwms\penteados\{}.inkcharcustomization", p.id);
    let arquivo = writer::pack_uncompressed(&[(resource_path_hash(&recurso), gerar(p)?)])?;
    let xl = format!("customizations:\n  {}:\n    - {}\n", p.corpo, recurso);
    let archive = saida.join(format!("{}.archive", p.id));
    let config = saida.join(format!("{}.archive.xl", p.id));
    let mut assets = Vec::new();
    if let Some(replacer) = origem {
        let [tpp, fpp] = replacer.chaves;
        let pares = [(tpp, resource_path_hash(p.tpp)), (fpp, resource_path_hash(p.fpp))];
        if let Some(primeira) = replacer.primeira_separada {
            // Mantém a precedência dos arquivos caso eles compartilhem outros recursos.
            let mut arquivos = [replacer.terceira, primeira];
            arquivos.sort_by(|a, b| {
                a.path.as_os_str().as_encoded_bytes().cmp(b.path.as_os_str().as_encoded_bytes())
            });
            for (indice, fonte) in arquivos.into_iter().enumerate() {
                let destino = saida.join(format!("{}-assets-{}.archive", p.id, indice + 1));
                assets.push((fonte, pares, 1, destino));
            }
        } else {
            let destino = saida.join(format!("{}-assets.archive", p.id));
            assets.push((replacer.terceira, pares, 2, destino));
        }
    }

    fs::create_dir(saida).map_err(|e| format!("{}: {e}", saida.display()))?;
    let gravar = || -> Result<(), String> {
        for (fonte, pares, esperado, destino) in &assets {
            let trocados = troca_de_indice::copiar_com_novas_chaves(fonte, destino, *pares, false)?;
            if trocados.len() != *esperado {
                return Err(format!("{}: recurso .app de origem ausente", fonte.path.display()));
            }
        }
        fs::write(&archive, arquivo)
            .and_then(|()| fs::write(&config, xl))
            .map_err(|e| format!("{}: {e}", saida.display()))
    };
    if let Err(erro) = gravar() {
        for caminho in [&archive, &config].into_iter().chain(assets.iter().map(|(_, _, _, p)| p)) {
            let _ = fs::remove_file(caminho);
        }
        let _ = fs::remove_dir(saida);
        return Err(erro);
    }
    Ok(())
}

fn aparencias_do_app(bytes: &[u8]) -> Result<Vec<String>, String> {
    use cr2w::{parse_cr2w_index, read_chunk_fields, read_exports, read_names, read_string_dict};
    let idx = parse_cr2w_index(bytes)?;
    let dict = read_string_dict(bytes, &idx.tables[0])?;
    let names = read_names(bytes, &idx.tables[1], &dict)?;
    let exports = read_exports(bytes, &idx.tables[4], &names)?;
    let raiz = exports
        .first()
        .filter(|e| e.class_name == "appearanceAppearanceResource")
        .ok_or("raiz do .app inválida")?;
    let (campos, _) = read_chunk_fields(bytes, raiz, &names)?;
    let referencias = campos
        .iter()
        .find(|f| f.name == "appearances")
        .ok_or("o .app não declara appearances")?;
    let mut itens = referencias.value.chunks_exact(4);
    let inteiro = |s: &[u8]| -> Result<usize, String> {
        Ok(u32::from_le_bytes(s.try_into().map_err(|_| "referência inválida")?) as usize)
    };
    let qtd = inteiro(itens.next().ok_or("lista de aparências vazia")?)?;
    if qtd == 0 || qtd > 4096 || qtd != itens.len() || !itens.remainder().is_empty() {
        return Err("lista de aparências inválida".into());
    }
    let mut chaves = std::collections::HashSet::new();
    let mut resultado = Vec::with_capacity(qtd);
    for referencia in itens {
        let i = inteiro(referencia)?
            .checked_sub(1)
            .ok_or("referência de aparência vazia")?;
        let item = exports
            .get(i)
            .filter(|e| e.class_name == "appearanceAppearanceDefinition")
            .ok_or("entrada de aparência inválida")?;
        let (campos, _) = read_chunk_fields(bytes, item, &names)?;
        let nome = campos
            .iter()
            .find(|f| f.name == "name" && f.red_type == "CName")
            .ok_or("aparência sem nome")?;
        let indice = u16::from_le_bytes(
            nome.value
                .as_slice()
                .try_into()
                .map_err(|_| "nome inválido")?,
        ) as usize;
        let (_, nome) = names
            .get(indice)
            .ok_or("nome da aparência fora da tabela")?;
        if !nome_valido(nome) || !chaves.insert(nome.as_str()) {
            return Err("nome de aparência inválido ou repetido".into());
        }
        resultado.push(nome.clone());
    }
    Ok(resultado)
}

pub(super) fn converter(args: &[String]) -> Result<(), String> {
    const USO_CONVERTER: &str = "uso: bwms archive converter-penteado <replacer.archive> <id> <pasta-nova> [paleta.json] [--fpp <primeira.archive>]";
    let [origem, id, destino, opcoes @ ..] = args else {
        return Err(USO_CONVERTER.into());
    };
    let (paleta, caminho_fpp) = match opcoes {
        [] => (None, None),
        [paleta] if paleta != "--fpp" => (Some(paleta), None),
        [flag, fpp] if flag == "--fpp" => (None, Some(fpp)),
        [paleta, flag, fpp] if paleta != "--fpp" && flag == "--fpp" => (Some(paleta), Some(fpp)),
        _ => return Err(USO_CONVERTER.into()),
    };
    if !nome_valido(id) || id.len() > 48 {
        return Err("id inválido".into());
    }
    let abrir = |caminho: &str| {
        let archive = Archive::open(Path::new(caminho)).map_err(|e| format!("{caminho}: {e}"))?;
        if !archive.crc_ok {
            return Err(format!("{caminho}: o checksum do índice do .archive é inválido"));
        }
        Ok(archive)
    };
    let terceira = abrir(origem)?;
    let primeira_separada = caminho_fpp.map(|caminho| abrir(caminho)).transpose()?;
    let primeira = primeira_separada.as_ref().unwrap_or(&terceira);
    let chaves: std::collections::HashSet<_> = terceira
        .entries
        .iter()
        .chain(primeira_separada.iter().flat_map(|archive| &archive.entries))
        .map(|e| e.name_hash)
        .collect();
    let alvos: Vec<_> = slots_cabelo::detectar(|hash| chaves.contains(&hash)).collect();
    let [alvo] = alvos.as_slice() else {
        return Err("os archives precisam substituir um único penteado de uma única variante".into());
    };
    let (tpp, fpp) =
        slots_cabelo::recursos_do_slot(alvo.corpo, alvo.indice).ok_or("slot fora do catálogo")?;
    let contem = |archive: &Archive, hash| {
        archive.entries.iter().any(|entrada| entrada.name_hash == hash)
    };
    if let Some(primeira) = &primeira_separada {
        if !contem(&terceira, tpp) || !contem(primeira, fpp)
            || contem(&terceira, fpp) || contem(primeira, tpp)
        {
            return Err("use o .archive de terceira pessoa como origem e o de primeira pessoa em --fpp".into());
        }
        if terceira.dependencies.contains(&fpp) || primeira.dependencies.contains(&tpp) {
            return Err("um .archive depende da chave de penteado que o outro .archive substituiria".into());
        }
    } else if !alvo.primeira_pessoa || !alvo.terceira_pessoa {
        return Err("o replacer precisa das duas perspectivas; para archives separados, informe --fpp".into());
    }
    let terceiro = format!("mod\\bwms\\penteados\\{id}_tpp.app");
    let primeiro = format!("mod\\bwms\\penteados\\{id}_fpp.app");
    let corpo = match alvo.corpo {
        Corpo::Feminino => "female",
        Corpo::Masculino => "male",
    };
    let campos_da_paleta = if let Some(paleta) = paleta {
        let texto = fs::read_to_string(paleta).map_err(|e| format!("{paleta}: {e}"))?;
        let mut objeto = json::ler(&texto)?;
        let Valor::Objeto(campos) = &mut objeto else {
            return Err("paleta.json precisa ser um objeto".into());
        };
        campos.retain(|(k, _)| {
            matches!(
                k.as_str(),
                "label" | "appearances" | "firstPersonAppearance"
            )
        });
        std::mem::take(campos)
    } else {
        let ler_app = |archive: &Archive, hash, perspectiva| {
            let bytes = extract::extract_one(archive, hash)
                .map_err(|e| format!("{perspectiva}: {e}. Para arquivos comprimidos, informe a paleta JSON com os nomes das aparências."))?;
            aparencias_do_app(&bytes)
        };
        let cores = ler_app(&terceira, tpp, "terceira pessoa")?;
        let primeira = ler_app(primeira, fpp, "primeira pessoa")?;
        let fpp = primeira.iter().find(|nome| *nome == "default").or_else(|| (primeira.len() == 1).then(|| &primeira[0]))
            .ok_or("o .app de primeira pessoa tem várias aparências sem default; informe firstPersonAppearance na paleta JSON")?;
        vec![
            (
                "appearances".into(),
                Valor::Lista(cores.into_iter().map(Valor::Texto).collect()),
            ),
            ("firstPersonAppearance".into(), Valor::Texto(fpp.clone())),
        ]
    };
    let mut campos = campos_da_paleta;
    campos.extend([
        ("id".into(), Valor::Texto(id.clone())),
        ("body".into(), Valor::Texto(corpo.into())),
        ("thirdPerson".into(), Valor::Texto(terceiro)),
        ("firstPerson".into(), Valor::Texto(primeiro)),
    ]);
    let manifesto = Valor::Objeto(campos);
    let p = ler(&manifesto)?;
    let replacer = Replacer {
        terceira: &terceira,
        primeira_separada: primeira_separada.as_ref(),
        chaves: [tpp, fpp],
    };
    publicar(&p, Path::new(destino), Some(replacer))?;
    println!(
        "Penteado {} convertido em uma opção adicional em {destino}.",
        alvo.indice + 1
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_de_teste(nome: &str) -> Vec<u8> {
        use cr2w::Cr2wField;
        let nomes = [
            "",
            "appearanceAppearanceResource",
            "appearanceAppearanceDefinition",
            "appearances",
            "array:handle:appearanceAppearanceDefinition",
            "name",
            "CName",
            nome,
        ];
        let idx = |nome: &str| nomes.iter().position(|&n| n == nome).map(|i| i as u16);
        let raiz = cr2w::write_chunk_fields(
            &[Cr2wField {
                name: "appearances".into(),
                red_type: "array:handle:appearanceAppearanceDefinition".into(),
                value: [1u32.to_le_bytes(), 2u32.to_le_bytes()].concat(),
            }],
            &[],
            &idx,
            true,
        )
        .unwrap();
        let item = cr2w::write_chunk_fields(
            &[Cr2wField {
                name: "name".into(),
                red_type: "CName".into(),
                value: idx(nome).unwrap().to_le_bytes().to_vec(),
            }],
            &[],
            &idx,
            true,
        )
        .unwrap();
        cr2w::novo_recurso_sem_buffers(
            &nomes,
            &[],
            &[
                ("appearanceAppearanceResource", raiz),
                ("appearanceAppearanceDefinition", item),
            ],
        )
        .unwrap()
    }

    #[test]
    fn converte_replacer_sem_clobber_e_sem_manter_o_slot_antigo() {
        use bwms_primitives::resource_path_hash;
        let raiz =
            std::env::temp_dir().join(format!("bwms-converter-penteado-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        fs::create_dir(&raiz).unwrap();
        let (tpp, fpp) = slots_cabelo::recursos_do_slot(Corpo::Feminino, 9).unwrap();
        let terceira = app_de_teste("castanho");
        let primeira = app_de_teste("default");
        let bytes =
            writer::pack_uncompressed(&[(tpp, terceira.clone()), (fpp, primeira.clone())]).unwrap();
        let antigo = raiz.join("antigo.archive");
        fs::write(&antigo, &bytes).unwrap();
        let saida = raiz.join("adicional");
        let args = [
            antigo.to_str().unwrap().into(),
            "novo_cabelo".into(),
            saida.to_str().unwrap().into(),
        ];
        converter(&args).unwrap();
        assert!(converter(&args).is_err());
        assert_eq!(fs::read(antigo).unwrap(), bytes);
        let ativos = Archive::open(&saida.join("novo_cabelo-assets.archive")).unwrap();
        assert!(ativos.crc_ok);
        let arq =
            |sufixo| resource_path_hash(&format!("mod\\bwms\\penteados\\novo_cabelo_{sufixo}.app"));
        assert_eq!(extract::extract_one(&ativos, arq("tpp")).unwrap(), terceira);
        assert_eq!(extract::extract_one(&ativos, arq("fpp")).unwrap(), primeira);
        assert!(!ativos
            .entries
            .iter()
            .any(|e| e.name_hash == tpp || e.name_hash == fpp));
        assert!(saida.join("novo_cabelo.archive").is_file());
        assert!(fs::read_to_string(saida.join("novo_cabelo.archive.xl"))
            .unwrap()
            .contains("female:"));
        fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn converte_slots_com_perspectivas_separadas_e_preserva_a_ordem_dos_archives() {
        use bwms_primitives::resource_path_hash;
        let raiz = std::env::temp_dir().join(format!("bwms-penteado-dividido-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        fs::create_dir(&raiz).unwrap();

        let (tpp, fpp) = slots_cabelo::recursos_do_slot(Corpo::Feminino, 9).unwrap();
        let terceira = app_de_teste("castanho");
        let primeira = app_de_teste("default");
        let compartilhado = 0x1994;
        let bytes_tpp = writer::pack_uncompressed(&[(tpp, terceira.clone()), (compartilhado, terceira.clone())]).unwrap();
        let bytes_fpp = writer::pack_uncompressed(&[(fpp, primeira.clone()), (compartilhado, primeira.clone())]).unwrap();
        let tpp_path = raiz.join("20-terceira.archive");
        let fpp_path = raiz.join("10-primeira.archive");
        let saida = raiz.join("separados");
        fs::write(&tpp_path, &bytes_tpp).unwrap();
        fs::write(&fpp_path, &bytes_fpp).unwrap();

        let args = [
            tpp_path.to_str().unwrap().into(),
            "separado".into(),
            saida.to_str().unwrap().into(),
            "--fpp".into(),
            fpp_path.to_str().unwrap().into(),
        ];
        let mut invertidos = args.clone();
        invertidos.swap(0, 4);
        assert!(converter(&invertidos).unwrap_err().contains("terceira pessoa"));
        assert!(!saida.exists());
        assert!(converter(&args[..3]).unwrap_err().contains("--fpp"));
        assert!(!saida.exists());

        converter(&args).unwrap();
        assert_eq!(fs::read(tpp_path).unwrap(), bytes_tpp);
        assert_eq!(fs::read(fpp_path).unwrap(), bytes_fpp);
        for (numero, sufixo, corpo) in [(1, "fpp", primeira), (2, "tpp", terceira)] {
            let destino = saida.join(format!("separado-assets-{numero}.archive"));
            let archive = Archive::open(&destino).unwrap();
            assert!(archive.crc_ok);
            let hash = resource_path_hash(&format!(r"mod\bwms\penteados\separado_{sufixo}.app"));
            assert_eq!(extract::extract_one(&archive, hash).unwrap(), corpo);
            assert_eq!(extract::extract_one(&archive, compartilhado).unwrap(), corpo);
            assert!(!archive.entries.iter().any(|e| e.name_hash == tpp || e.name_hash == fpp));
        }
        assert!(saida.join("separado.archive").is_file());
        assert!(saida.join("separado.archive.xl").is_file());
        fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn penteado_gera_as_duas_perspectivas_e_identidades_distintas() {
        let json = json::ler(
            r#"{
            "id":"autor_um","body":"female","label":"Curto",
            "thirdPerson":"mod/tpp.app","firstPerson":"mod/fpp.app",
            "appearances":["castanho","preto"]
        }"#,
        )
        .unwrap();
        let p = ler(&json).unwrap();
        let recurso = gerar(&p).unwrap();
        let idx = cr2w::parse_cr2w_index(&recurso).unwrap();
        assert_eq!(
            idx.header.crc32,
            cr2w::header_crc32(&idx.header, &idx.tables)
        );
        assert_eq!(idx.header.objects_end as usize, recurso.len());
        for (i, t) in idx
            .tables
            .iter()
            .enumerate()
            .filter(|(_, t)| t.item_count > 0)
        {
            assert_eq!(t.crc32, cr2w::crc32(cr2w::table_bytes(&recurso, t, i)));
        }
        let dict = cr2w::read_string_dict(&recurso, &idx.tables[0]).unwrap();
        let names = cr2w::read_names(&recurso, &idx.tables[1], &dict).unwrap();
        let imports = cr2w::read_imports(&recurso, &idx.tables[2], &dict, &names).unwrap();
        assert_eq!(
            imports
                .iter()
                .map(|i| i.depot_path.as_str())
                .collect::<Vec<_>>(),
            ["mod/tpp.app", "mod/fpp.app"]
        );
        let exports = cr2w::read_exports(&recurso, &idx.tables[4], &names).unwrap();
        assert_eq!(
            exports
                .iter()
                .map(|e| e.class_name.as_str())
                .collect::<Vec<_>>(),
            [RAIZ, SWITCHER, SWITCHER, APP, APP]
        );
        let campo = |ch, name: &str| {
            let (campos, resto) = cr2w::read_chunk_fields(&recurso, &exports[ch], &names).unwrap();
            assert!(resto.is_empty());
            cr2w::decode_field_value(
                &campos.into_iter().find(|f| f.name == name).unwrap(),
                &names,
            )
        };
        assert_eq!(
            campo(0, "headCustomizationOptions"),
            "[4] →chunk #1, →chunk #2, →chunk #3, →chunk #4"
        );
        for c in 1..=2 {
            let opcoes = campo(c, "options");
            assert!(
                opcoes.contains("CName(bwms_hair_autor_um_tpp)")
                    && opcoes.contains("CName(bwms_hair_autor_um_fpp)")
            );
            assert!(opcoes.contains("Curto [autor_um]"));
        }
        assert_eq!(campo(3, "resource"), "→import #1");
        assert_eq!(campo(4, "resource"), "→import #2");
        assert_eq!(campo(4, "hidden"), "true");
        assert!(campo(3, "definitions").contains("CName(castanho)"));
        assert!(campo(4, "definitions").contains("CName(default)"));
    }
}
