//! Aviso de dependências do guarda-roupa com a cobertura da ponte do BWMS.

use std::{fs, path::Path};

const CLASSE: &str = "public class RequirementsPopup {";
const METODO: &str = "public static func Show(controller: ref<worlduiIGameController>) -> ref<inkGameNotificationToken> {";
const ABRIR_POPUP: &str = "return GenericMessageNotification.Show(";
const BUSCAR_TEXTO: &str = "GetLocalizedTextByKey(n\"UI-EquipmentEx-NotificationRequirements\"),";

const PARAMETROS_ORIGINAIS: [&str; 7] = [
    "let params = new inkTextParams();",
    r#"params.AddString("archive_xl_req", CompatibilityManager.RequiredArchiveXL());"#,
    r#"params.AddString("tweak_xl_req", CompatibilityManager.RequiredTweakXL());"#,
    r#"params.AddString("codeware_req", CompatibilityManager.RequiredCodeware());"#,
    r#"params.AddString("archive_xl_ver", ArchiveXL.Version());"#,
    r#"params.AddString("tweak_xl_ver", TweakXL.Version());"#,
    r#"params.AddString("codeware_ver", Codeware.Version());"#,
];

const AVISO: &str = r#"        let bwmsLanguage: Int32 = BwmsIdiomaDoMenu(null);
        let bwmsController: ref<inkGameController> = controller as inkGameController;
        if IsDefined(bwmsController) {
            let bwmsPlayer: ref<GameObject> = bwmsController.GetPlayerControlledObject();
            if IsDefined(bwmsPlayer) {
                bwmsLanguage = BwmsIdiomaDoMenu(GameInstance.GetSettingsSystem(bwmsPlayer.GetGame()));
            };
        };
        let bwmsRequired: String = "\nCodeware " + CompatibilityManager.RequiredCodeware()
            + "\nArchiveXL " + CompatibilityManager.RequiredArchiveXL()
            + "\nTweakXL " + CompatibilityManager.RequiredTweakXL();
        let bwmsCovered: String = "\n@VERSOES_COBERTAS@";
        let bwmsRequirementsText: String;
        switch bwmsLanguage {
            case 1:
                bwmsRequirementsText = "Versões exigidas pelo Equipment-EX:" + bwmsRequired
                    + "\n\nVersões cobertas pelo BWMS:" + bwmsCovered;
                break;
            case 2:
                bwmsRequirementsText = "Equipment-EX 要求的版本：" + bwmsRequired
                    + "\n\nBWMS 支持的版本：" + bwmsCovered;
                break;
            default:
                bwmsRequirementsText = "Versions required by Equipment-EX:" + bwmsRequired
                    + "\n\nVersions covered by BWMS:" + bwmsCovered;
        };
"#;

pub(super) fn arquivo_do_popup(caminho: &Path) -> bool {
    matches!(caminho.file_name().and_then(|n| n.to_str()), Some("RequirementsPopup.reds" | "EquipmentEx.reds"))
}

pub(super) fn ajustar_arquivo(caminho: &Path) -> Option<String> {
    if !arquivo_do_popup(caminho) {
        return None;
    }
    ajustar_popup(&fs::read_to_string(caminho).ok()?)
}

fn ajustar_popup(texto: &str) -> Option<String> {
    let mut linhas: Vec<&str> = texto.split_inclusive('\n').collect();
    if !linhas.iter().any(|l| l.trim() == "module EquipmentEx") {
        return None;
    }
    let classe = linhas.iter().position(|l| l.trim() == CLASSE)?;
    let metodo = classe + 1 + linhas.get(classe + 1..)?.iter().position(|l| !l.trim().is_empty())?;
    if linhas[metodo].trim() != METODO {
        return None;
    }
    let fim = metodo + 1 + linhas.get(metodo + 1..)?.iter().position(|l| l.trim() == "}")?;
    let corpo = &linhas[metodo + 1..fim];
    let retornar = metodo + 1 + corpo.iter().position(|l| l.trim() == ABRIR_POPUP)?;
    let texto = metodo + 1 + corpo.iter().position(|l| l.trim() == BUSCAR_TEXTO)?;
    if retornar >= texto || !corpo.iter().any(|l| l.contains("CompatibilityManager.RequiredCodeware()")) {
        return None;
    }
    let usa_parametros_originais = linhas[metodo + 1..retornar].iter().map(|l| l.trim())
        .filter(|l| !l.is_empty()).eq(PARAMETROS_ORIGINAIS)
        && linhas.get(texto + 1).is_some_and(|l| l.trim() == "params,");
    let cobertura = crate::mods_do_usuario::VERSOES_COBERTAS.map(|(nome, versao)| format!("{nome} {versao}")).join("\\n");
    let aviso = AVISO.replace("@VERSOES_COBERTAS@", &cobertura);
    linhas[texto] = "            bwmsRequirementsText,\n";
    if usa_parametros_originais {
        linhas.remove(texto + 1);
        linhas.splice(metodo + 1..retornar, [aviso.as_str()]);
    } else {
        linhas.insert(retornar, &aviso);
    }
    Some(linhas.concat())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn popup_separa_requisitos_do_mod_da_cobertura_do_bwms() {
        let parametros = PARAMETROS_ORIGINAIS.join("\r\n");
        let fonte = format!(
            "module EquipmentEx\r\n{CLASSE}\r\n{METODO}\r\n{parametros}\r\n{ABRIR_POPUP}\r\ncontroller,\r\n{BUSCAR_TEXTO}\r\nparams,\r\nGenericMessageNotificationType.OK\r\n);\r\n}}\r\n}}\r\n"
        );
        let atual = ajustar_popup(&fonte).unwrap();
        assert!(atual.contains("Versões cobertas pelo BWMS"));
        assert!(atual.contains("Versions covered by BWMS"));
        assert!(atual.contains("BWMS 支持的版本"));
        for (nome, versao) in crate::mods_do_usuario::VERSOES_COBERTAS {
            assert!(atual.contains(&format!("{nome} {versao}")), "{nome} {versao}");
        }
        assert!(!atual.contains("GetLocalizedTextByKey("));
        assert!(!atual.contains(".Version()"));
        assert!(atual.contains("BwmsIdiomaDoMenu(GameInstance.GetSettingsSystem(bwmsPlayer.GetGame()))"));
        assert!(atual.contains("CompatibilityManager.RequiredArchiveXL()"));
        assert!(atual.contains("CompatibilityManager.RequiredTweakXL()"));
        assert!(!atual.contains("inkTextParams"));
        assert!(atual.contains("bwmsRequirementsText,\nGenericMessageNotificationType.OK"));
        assert!(ajustar_popup(&fonte.replace("module EquipmentEx", "module Outro")).is_none());
        assert!(ajustar_popup(&fonte.replace(CLASSE, "public class OutraTela {")).is_none());
    }

    #[test]
    fn aviso_usa_o_idioma_do_bwms_antes_de_haver_jogador() {
        assert!(AVISO.contains("let bwmsLanguage: Int32 = BwmsIdiomaDoMenu(null);"));
        assert!(AVISO.contains("bwmsLanguage = BwmsIdiomaDoMenu(GameInstance.GetSettingsSystem(bwmsPlayer.GetGame()));"));
    }

    #[test]
    #[ignore = "requer a fonte do Equipment-EX distribuída pelo autor ou compilada a partir do fonte oficial"]
    fn preparar_popup_na_fonte_real() {
        let origem = std::env::var_os("BWMS_EEX_POPUP").unwrap();
        let destino = std::env::var_os("BWMS_EEX_POPUP_AJUSTADO").unwrap();
        let ajustado = ajustar_arquivo(Path::new(&origem)).expect("popup com a forma suportada");
        fs::write(destino, ajustado).unwrap();
    }
}
