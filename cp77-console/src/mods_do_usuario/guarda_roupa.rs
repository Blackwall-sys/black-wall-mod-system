//! Cobertura da interface e das roupas do guarda-roupa. O catálogo geral continua
//! valendo para chamadas de outros scripts, inclusive dentro do mesmo arquivo agrupado.

use super::{OrigemDaChamada, PLUGUE_RECURSOS, PLUGUE_VERSAO, VERSOES_COBERTAS};
use crate::scripts::blob::{self, Blob, Pool, TIPO_CLASSE, TIPO_FUNCAO};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const GERENTE: &str = "EquipmentEx.CompatibilityManager";
const PEDIDAS: [&str; 3] = ["1.21.4", "1.28.12", "1.12.2"];
static CONTRATO: OnceLock<Contrato> = OnceLock::new();

struct Contrato {
    chamada: OrigemDaChamada,
    fonte: PathBuf,
}

fn literal(b: &Blob, i: usize) -> Option<&str> {
    // Return, StringConst (índice no pool de textos), Nop. Um cálculo não é uma declaração fixa.
    let f = b.funcao(i).ok()?;
    let [0x27, 0x10, a, b1, c, d, 0] = *f.corpo else { return None };
    if !f.estatica() || f.tam_rt != 7 {
        return None;
    }
    b.textos.get(u32::from_le_bytes([a, b1, c, d]) as usize).map(String::as_str)
}

// O SCC guarda o destino de InvokeStatic na tabela de funções e o de InvokeVirtual
// no pool de nomes. Operadores globais como && não têm classe.
fn chamadas(b: &Blob, i: usize, diretas: &[usize], virtuais: &[&str]) -> Option<()> {
    let f = b.funcao(i).ok()?;
    let (codigo, refs, _) = blob::percorrer(f.corpo, f.tam_rt).ok()?;
    let mut diretas = diretas.iter();
    let mut virtuais = virtuais.iter();
    for r in refs {
        match r.pool {
            Pool::Def(TIPO_FUNCAO) => {
                let alvo = r.indice as usize;
                if b.defs.get(alvo)?.pai != 0 && *diretas.next()? != alvo {
                    return None;
                }
            }
            Pool::Nome if codigo.iter().any(|op| op.op == 37 && op.pos + 5 == r.pos) => {
                if *virtuais.next()? != b.nome(r.indice) {
                    return None;
                }
            }
            _ => {}
        }
    }
    (diretas.next().is_none() && virtuais.next().is_none()).then_some(())
}

fn popup_pareado(b: &Blob, abrir: usize) -> Option<()> {
    // O script anterior testava fase == 1 e nunca entregava a fase 2 ao Rust.
    // Confira a comparação e a native no Open ativo, mesmo com um cache reaproveitado.
    let f = b.funcao(abrir).ok()?;
    let (_, refs, _) = blob::percorrer(f.corpo, f.tam_rt).ok()?;
    let mut aceita_pendente = false;
    for r in refs.iter().filter(|r| r.pool == Pool::Def(TIPO_FUNCAO)) {
        let d = b.defs.get(r.indice as usize)?;
        if d.pai != 0 {
            continue;
        }
        match b.nome(d.nome) {
            "OperatorNotEqual;Uint32Uint32;Bool" => aceita_pendente = true,
            "BwmsWidgetConcluirInicializacao" => {
                return (aceita_pendente && b.funcao(r.indice as usize).ok()?.nativa()).then_some(());
            }
            _ => {}
        }
    }
    None
}

fn conferir(b: &Blob, origens: &BTreeMap<PathBuf, PathBuf>) -> Option<Contrato> {
    // O nome curto se repete em outras classes. Conferir também o dono e a assinatura
    // do SCC, inclusive quando a distribuição agrupa todo o módulo em um arquivo.
    let mut metodos = BTreeMap::new();
    for (i, d) in b.defs.iter().enumerate() {
        if d.tipo != TIPO_FUNCAO {
            continue;
        }
        let Some(pai) = b.defs.get(d.pai as usize).filter(|p| p.tipo == TIPO_CLASSE) else {
            continue;
        };
        let classe = b.nome(pai.nome);
        if !matches!(
            classe,
            GERENTE
                | "EquipmentEx"
                | "Codeware.UI.HubTextInput"
                | "Codeware.UI.InMenuPopup"
                | "BwmsTextInput"
                | "Codeware"
                | "ArchiveXL"
                | "TweakXL"
                | "EquipmentEx.OutfitSavePopup"
                | "EquipmentEx.OutfitSystem"
                | "EquipmentEx.WardrobeScreenController"
        ) {
            continue;
        }
        if metodos.insert((classe, b.nome(d.nome)), i).is_some() {
            return None;
        }
    }
    let metodo = |classe: &str, nome: &str| metodos.get(&(classe, nome)).copied();
    if literal(b, metodo("EquipmentEx", "Version;")?)? != "1.3.3" {
        return None;
    }
    let indice = metodo(GERENTE, "CheckRequirements;")?;
    let def = b.defs.get(indice)?;
    let (arquivo, linha, caminho) = b.origem_da_funcao(def)?;
    let caminho = PathBuf::from(caminho.replace('\\', "/"));
    let fonte = origens.get(&caminho).unwrap_or(&caminho);
    let texto = std::fs::read_to_string(fonte).ok()?;
    if super::pasta_mods::ler_requisitos_do_equipment_ex(&texto)? != PEDIDAS {
        return None;
    }
    let mut verificacoes = [0; 6];
    for (par, ((classe, _), versao)) in verificacoes.chunks_exact_mut(2).zip(VERSOES_COBERTAS.into_iter().zip(PEDIDAS)) {
        let exigir = metodo(classe, "Require")?;
        let requerida = metodo(GERENTE, &format!("Required{classe};"))?;
        let native = b.funcao(exigir).ok()?;
        if !native.estatica() || !native.nativa() || literal(b, requerida)? != versao {
            return None;
        }
        par.copy_from_slice(&[exigir, requerida]);
    }
    chamadas(b, indice, &verificacoes, &[])?;
    popup_pareado(b, metodo("Codeware.UI.InMenuPopup", "Open;inkGameController")?)?;
    chamadas(
        b,
        metodo("EquipmentEx.OutfitSavePopup", "OnInitialize")?,
        &[metodo("Codeware.UI.InMenuPopup", "OnInitialize")?],
        &["SetText;String", "SelectAll;", "RequestSetFocus;", "UpdateOverwriteWarning;"],
    )?;
    for (classe, nome) in [
        ("EquipmentEx.WardrobeScreenController", "OnInitialize"),
        ("Codeware.UI.HubTextInput", "SelectAll;"),
        ("Codeware.UI.HubTextInput", "RequestSetFocus;"),
        ("BwmsTextInput", "SelectAll;"),
        ("BwmsTextInput", "RequestSetFocus;"),
        ("BwmsTextInput", "Focus;inkGameController"),
    ] {
        if !b.funcao(metodo(classe, nome)?).ok()?.tem_corpo() {
            return None;
        }
    }
    for nome in ["EnableGarmentOffsets", "DisableGarmentOffsets"] {
        let alvo = metodo("ArchiveXL", nome)?;
        let native = b.funcao(alvo).ok()?;
        if !native.estatica() || !native.nativa() {
            return None;
        }
        chamadas(b, metodo("EquipmentEx.OutfitSystem", &format!("{nome};"))?, &[alvo], &[])?;
    }
    if !b.funcao(indice).ok()?.estatica() {
        return None;
    }
    let funcao = super::nome_no_motor(b, indice)?;
    Some(Contrato {
        chamada: OrigemDaChamada { arquivo, linha, funcao },
        fonte: fonte.clone(),
    })
}

pub(crate) fn preparar(cache: &Path, assinatura: &str, origens: &BTreeMap<PathBuf, PathBuf>) {
    if !assinatura.contains("/EquipmentEx.reds") && !assinatura.contains("/CompatibilityManager.reds") {
        return;
    }
    let Ok(b) = blob::ler(cache) else { return };
    if let Some(contrato) = conferir(&b, origens) {
        crate::log_dev!("[guarda-roupa] interface e roupas 1.3.3 compiladas em {:?}", contrato.chamada);
        let _ = CONTRATO.set(contrato);
    }
}

pub(super) fn cobre_fonte(fonte: &Path, pedidas: [&str; 3]) -> bool {
    pedidas == PEDIDAS && CONTRATO.get().is_some_and(|c| c.fonte == fonte)
}

fn cobertura(plugue: usize, pedida: &str, origem: Option<OrigemDaChamada>, contrato: Option<&Contrato>, pronto: bool) -> &'static str {
    let geral = VERSOES_COBERTAS[plugue].1;
    if pronto
        && matches!(plugue, PLUGUE_VERSAO | PLUGUE_RECURSOS)
        && pedida == PEDIDAS[plugue]
        && contrato.is_some_and(|c| Some(c.chamada) == origem)
    {
        PEDIDAS[plugue]
    } else {
        geral
    }
}

fn pontes_ativas() -> bool {
    // A montagem da grade usa a biblioteca externa e a entrega assíncrona. O registro de
    // Enable/Disable por si só não garante que o montador de roupas esteja recebendo a flag.
    crate::interface::spawn_de_widget::bibliotecas_no_ar()
        && crate::interface::inicializacao_do_popup_no_ar()
        && crate::roupas_e_armas::montador_no_ar()
}

pub(super) fn cobertura_da_chamada(plugue: usize, pedida: &str, origem: Option<OrigemDaChamada>) -> &'static str {
    cobertura(plugue, pedida, origem, CONTRATO.get(), pontes_ativas())
}

pub(super) fn pendencia() -> Option<(Option<PathBuf>, super::MotivoLocalizado)> {
    let c = CONTRATO.get()?;
    if pontes_ativas() {
        return None;
    }
    Some((
        Some(c.fonte.clone()),
        super::MotivoLocalizado::com_contexto(
            "Equipment-EX 1.3.3",
            [
                "O BWMS não conseguiu ativar todas as funções de interface e montagem de roupas.",
                "BWMS could not enable all required UI and garment functions.",
                "BWMS 未能启用所有必需的界面和服装装配功能。",
            ],
        ),
    ))
}

// A leitura do cache vem antes da instalação dos ganchos. Só publicar a cobertura
// depois do último deles, inclusive se o mod ainda não chamou Require.
pub(crate) fn relatar() {
    if CONTRATO.get().is_none() {
        return;
    }
    let linha = match pendencia() {
        Some((_, motivo)) => motivo.original,
        None => format!(
            "BWMS {0} ativou a interface e a montagem de roupas para este mod. / BWMS {0} enabled the UI and garment features for this mod.",
            crate::BWMS_VERSION
        ),
    };
    super::pasta_mods::anexar_ao_relatorio("Equipment-EX 1.3.3 / BWMS", &[linha]);
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::mods_do_usuario::{cobertura_atende, PLUGUE_TWEAKS};

    #[test]
    fn cobertura_fica_na_chamada_verificada_com_as_duas_pontes_ativas() {
        let chamada = OrigemDaChamada {
            arquivo: 0xcafe_bb69,
            linha: 8,
            funcao: 42,
        };
        let c = Contrato {
            chamada,
            fonte: PathBuf::from("EquipmentEx.reds"),
        };
        for (plugue, futura) in [(PLUGUE_VERSAO, "1.21.5"), (PLUGUE_RECURSOS, "1.28.13")] {
            let pedida = PEDIDAS[plugue];
            let geral = VERSOES_COBERTAS[plugue].1;
            assert!(!cobertura_atende(geral, pedida));
            assert_eq!(cobertura(plugue, pedida, Some(chamada), Some(&c), true), pedida);
            assert_eq!(cobertura(plugue, futura, Some(chamada), Some(&c), true), geral);
            assert_eq!(cobertura(plugue, pedida, Some(chamada), Some(&c), false), geral);
            assert_eq!(cobertura(plugue, pedida, Some(chamada), None, true), geral);
            for outra in [
                None,
                Some(OrigemDaChamada { linha: 9, ..chamada }),
                Some(OrigemDaChamada {
                    arquivo: 0xcafe_bb70,
                    ..chamada
                }),
                Some(OrigemDaChamada { funcao: 43, ..chamada }),
            ] {
                assert_eq!(cobertura(plugue, pedida, outra, Some(&c), true), geral);
            }
        }
        assert_eq!(cobertura(PLUGUE_TWEAKS, "1.12.3", Some(chamada), Some(&c), true), "1.12.2");
    }

    #[test]
    #[ignore = "requer o cache SCC do Equipment-EX 1.3.3 e os scripts usados na compilação"]
    fn conferir_cache_do_guarda_roupa_sem_flexibilizar_o_mod() {
        let caminho = std::env::var_os("BWMS_CACHE_EEX_133").expect("BWMS_CACHE_EEX_133");
        let cache = Path::new(&caminho);
        let jogo = cache.ancestors().nth(3).expect("raiz do jogo");
        let origens = crate::scripts::compilacao_no_lancamento::origens_das_fontes_adaptadas(jogo, cache);
        let mut b = blob::ler(cache).expect("cache do SCC");
        let c = conferir(&b, &origens).expect("requisitos e ponte compilados");
        if let Some(anterior) = std::env::var_os("BWMS_CACHE_EEX_ANTIGO") {
            let antigo = blob::ler(Path::new(&anterior)).expect("cache anterior");
            assert!(conferir(&antigo, &origens).is_none(), "o popup antigo perde o pedido do motor");
        }
        assert!(c.fonte.is_file());
        assert_eq!(
            c.chamada.funcao,
            crate::cname::cname("EquipmentEx.CompatibilityManager::CheckRequirements;")
        );
        assert_eq!(c.chamada.funcao, 4_314_827_443_357_513_934);
        let origem = super::super::localizar_origens(&b, &[c.chamada].into(), &origens);
        assert_eq!(origem.get(&c.chamada), Some(&c.fonte));
        // Troca só a chamada de ligar pela de desligar. As duas funções, os nomes,
        // os números de versão e o arquivo original continuam disponíveis.
        let indice = |nome: &str| {
            (0..b.defs.len())
                .find(|&i| b.nome_da_funcao(i).as_deref() == Some(nome))
                .expect("método original")
        };
        let ligar = indice("EquipmentEx.OutfitSystem::EnableGarmentOffsets;");
        let desligar = indice("ArchiveXL::DisableGarmentOffsets");
        let f = b.funcao(ligar).expect("corpo");
        let (_, refs, _) = blob::percorrer(f.corpo, f.tam_rt).expect("chamadas");
        let alvo = refs.iter().find(|r| r.pool == Pool::Def(TIPO_FUNCAO)).expect("native");
        let pos = f.corpo.as_ptr() as usize - b.bytes.as_ptr() as usize + alvo.pos;
        b.bytes[pos..pos + 4].copy_from_slice(&(desligar as u32).to_le_bytes());
        assert!(conferir(&b, &origens).is_none());
        b.bytes[pos..pos + 4].copy_from_slice(&alvo.indice.to_le_bytes());
        assert!(conferir(&b, &origens).is_some());
        for nome in [
            "EnableGarmentOffsets",
            "DisableGarmentOffsets",
            "SelectAll;",
            "RequestSetFocus;",
            "CheckRequirements;",
            "BwmsWidgetConcluirInicializacao",
            "OperatorNotEqual;Uint32Uint32;Bool",
        ] {
            let i = b.nomes.iter().position(|s| s == nome).expect("método no cache");
            b.nomes[i].push('X');
            assert!(conferir(&b, &origens).is_none(), "{nome}");
            b.nomes[i].pop();
        }
        for versao in ["1.3.3", "1.21.4", "1.28.12", "1.12.2"] {
            let i = b.textos.iter().position(|s| s == versao).expect("versão no cache");
            b.textos[i].push('0');
            assert!(conferir(&b, &origens).is_none(), "{versao}");
            b.textos[i].pop();
        }
    }
}
