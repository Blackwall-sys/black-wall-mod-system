//! A conferência de `native func` declarada num `.reds` × registrada num binário. No jogo, uma native declarada que nenhum binário registra
//! derruba o bind dos scripts com SIGTRAP, e o jogo fecha sem mensagem. A regra é uma só para quem confere: o `bwms-helper natives` (o
//! `bwms-install.sh` e o `dist/pack-bwms.sh`), o `bwms mods checar` (com as natives do relatório do compilador) e a compilação dos scripts
//! na abertura do jogo (`cp77-console`, `scripts::compilacao_no_lancamento`).

/// `nome` aparece nos bytes de algum dos binários. Substring simples: os literais de texto do Rust ficam colados no binário, sem zero entre
/// eles, então um nome pode não ter delimitador (risco pequeno de falso positivo por coincidência, como um nome que é prefixo de outro).
/// O primeiro byte filtra a janela antes da comparação: são centenas de nomes contra um dylib de quase 2 MB.
pub fn registrada_em(nome: &str, binarios: &[Vec<u8>]) -> bool {
    let alvo = nome.as_bytes();
    let Some(&primeiro) = alvo.first() else {
        return false;
    };
    binarios.iter().any(|b| b.windows(alvo.len()).any(|w| w[0] == primeiro && w == alvo))
}

/// `nome` registrado pelo próprio jogo. A 2.5 tirou do bundle a declaração de natives que o executável ainda registra (`Log`,
/// `LogChannel`, `Trace`…), e a ponte do BWMS as declara de novo para mod de Windows compilar. O executável guarda o nome como texto C:
/// casa só com zero antes e depois (no 2.5, 1 ocorrência de cada uma das 8). Só para o nome que nenhum binário do BWMS registra, porque o
/// executável tem centenas de MB.
pub fn registrada_no_jogo(nome: &str, jogo: &[u8]) -> bool {
    let mut alvo = Vec::with_capacity(nome.len() + 2);
    alvo.push(0);
    alvo.extend_from_slice(nome.as_bytes());
    alvo.push(0);
    if alvo.len() < 3 {
        return false;
    }
    jogo.windows(alvo.len()).any(|w| w[1] == alvo[1] && w == alvo.as_slice())
}

/// Para métodos, o nome da classe e o do método devem estar no mesmo binário.
pub fn dono_e_nome_registrados(dono: Option<&str>, nome: &str, binarios: &[Vec<u8>]) -> bool {
    binarios.iter().any(|b| {
        let binario = std::slice::from_ref(b);
        dono.map_or(true, |classe| registrada_em(classe, binario)) && registrada_em(nome, binario)
    })
}

pub fn dono_e_nome_no_jogo(dono: Option<&str>, nome: &str, jogo: &[u8]) -> bool {
    dono.map_or(true, |classe| registrada_no_jogo(classe, jogo)) && registrada_no_jogo(nome, jogo)
}

/// Uma `native func` que o texto de um `.reds` declara.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeDeclarada<'a> {
    /// A linha da declaração; a primeira do arquivo é 1.
    pub linha: usize,
    /// A classe da anotação `@addMethod` ou a classe que contém o método. Uma função global tem `None`.
    pub dono: Option<&'a str>,
    pub nome: &'a str,
}

fn identificador(texto: &str) -> &str {
    let fim = texto.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(texto.len());
    &texto[..fim]
}

fn tamanho_do_comentario(bytes: &[u8]) -> usize {
    let mut i = 2;
    let mut abertos = 1;
    while i < bytes.len() && abertos != 0 {
        match &bytes[i..] {
            [b'/', b'*', ..] => { abertos += 1; i += 2; }
            [b'*', b'/', ..] => { abertos -= 1; i += 2; }
            _ => i += 1,
        }
    }
    i
}

fn tamanho_do_literal(texto: &str) -> usize {
    enum Contexto {
        Texto { aspas: u8, interpolado: bool },
        Expressao(usize),
    }

    let bytes = texto.as_bytes();
    let interpolado = bytes[0] == b's';
    let mut i = usize::from(interpolado);
    let mut contextos = vec![Contexto::Texto { aspas: bytes[i], interpolado }];
    i += 1;
    while let Some(contexto) = contextos.last_mut() {
        if i == bytes.len() {
            break;
        }
        match contexto {
            Contexto::Texto { aspas, interpolado } => match &bytes[i..] {
                [b'\\', b'(', ..] if *interpolado => {
                    contextos.push(Contexto::Expressao(1));
                    i += 2;
                }
                [b'\\', _, ..] => i += 2,
                [atual, ..] if atual == aspas => { contextos.pop(); i += 1; }
                _ => i += 1,
            },
            Contexto::Expressao(parenteses) => match &bytes[i..] {
                [b'(', ..] => { *parenteses += 1; i += 1; }
                [b')', ..] => {
                    *parenteses -= 1;
                    if *parenteses == 0 {
                        contextos.pop();
                    }
                    i += 1;
                }
                [b'/', b'/', ..] => {
                    i += bytes[i..].iter().position(|&b| b == b'\n').unwrap_or(bytes.len() - i);
                }
                [b'/', b'*', ..] => i += tamanho_do_comentario(&bytes[i..]),
                [b's', b'"', ..] => {
                    contextos.push(Contexto::Texto { aspas: b'"', interpolado: true });
                    i += 2;
                }
                [aspas @ (b'"' | b'\''), ..] => {
                    contextos.push(Contexto::Texto { aspas: *aspas, interpolado: false });
                    i += 1;
                }
                _ => i += 1,
            },
        }
    }
    i
}

fn lexemas(mut texto: &str) -> impl Iterator<Item = (&str, usize)> {
    let mut linha = 1;
    std::iter::from_fn(move || loop {
        let primeiro = texto.chars().next()?;
        let espaco = texto.len() - texto.trim_start().len();
        let (tamanho, ignorar) = if espaco != 0 {
            (espaco, true)
        } else if texto.starts_with("//") {
            (texto.find('\n').unwrap_or(texto.len()), true)
        } else if texto.starts_with("/*") {
            (tamanho_do_comentario(texto.as_bytes()), true)
        } else if matches!(primeiro, '"' | '\'') || texto.starts_with("s\"") {
            (tamanho_do_literal(texto), false)
        } else {
            (identificador(texto).len().max(primeiro.len_utf8()), false)
        };
        let linha_do_lexema = linha;
        let (lexema, resto) = texto.split_at(tamanho);
        linha += lexema.bytes().filter(|&b| b == b'\n').count();
        texto = resto;
        if !ignorar {
            return Some((lexema, linha_do_lexema));
        }
    })
}

fn nome_valido(lexema: &str) -> bool {
    lexema.as_bytes().first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
}

/// Lê declarações nativas globais, da classe ou de um método acrescentado por
/// anotação. O compilador aceita espaços e comentários entre os lexemas.
pub fn declaradas_em(texto: &str) -> Vec<NativeDeclarada<'_>> {
    let mut tokens = lexemas(texto).peekable();
    let mut dono = None;
    let mut extensao = None;
    let mut profundidade = 0usize;
    let mut linha_da_native = None;
    let mut achadas = Vec::new();
    while let Some((lexema, linha)) = tokens.next() {
        match lexema {
            "{" => {
                profundidade += 1;
                extensao = None;
                linha_da_native = None;
            }
            "}" => {
                profundidade = profundidade.saturating_sub(1);
                if profundidade == 0 {
                    dono = None;
                }
                linha_da_native = None;
            }
            _ if profundidade > usize::from(dono.is_some()) => {}
            "@" if tokens.next_if(|&(t, _)| t == "addMethod").is_some() => {
                extensao = None;
                if tokens.next_if(|&(t, _)| t == "(").is_some() {
                    let alvo = tokens.next_if(|&(t, _)| nome_valido(t));
                    if tokens.next_if(|&(t, _)| t == ")").is_some() {
                        extensao = alvo.map(|(nome, _)| nome);
                    }
                }
                linha_da_native = None;
            }
            "class" | "struct" if profundidade == 0 => {
                dono = tokens.next_if(|&(t, _)| nome_valido(t)).map(|(nome, _)| nome);
                extensao = None;
                linha_da_native = None;
            }
            "native" => linha_da_native = Some(linha),
            "public" | "protected" | "private" | "abstract" | "static" | "final" | "const" |
            "exec" | "cb" | "out" | "opt" | "quest" | "importonly" | "persistent" => {}
            "func" => {
                let classe = extensao.take().or(dono);
                if let Some(linha) = linha_da_native.take() {
                    if let Some((nome, _)) = tokens.next_if(|&(t, _)| nome_valido(t)) {
                        achadas.push(NativeDeclarada { linha, dono: classe, nome });
                    }
                }
            }
            "let" | "enum" | ";" => {
                extensao = None;
                linha_da_native = None;
            }
            _ => linha_da_native = None,
        }
    }
    achadas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_do_jogo_casa_so_como_texto_c_inteiro() {
        let exe = b"\x00ScriptLog\x00LogChannel\x00LogChannelError\x00";
        assert!(registrada_no_jogo("LogChannel", exe));
        assert!(registrada_no_jogo("LogChannelError", exe));
        assert!(!registrada_no_jogo("Log", exe), "prefixo de outro nome não conta");
        assert!(!registrada_no_jogo("Channel", exe), "pedaço do meio não conta");
        assert!(!registrada_no_jogo("", exe));
    }

    fn nomes(texto: &str) -> Vec<&str> {
        declaradas_em(texto).iter().map(|d| d.nome).collect()
    }

    #[test]
    fn nome_nos_bytes_mesmo_sem_delimitador() {
        let bin = vec![b"xxBwmsExisteBwmsOutraZ".to_vec()];
        assert!(registrada_em("BwmsExiste", &bin));
        assert!(registrada_em("BwmsOutra", &bin));
        assert!(!registrada_em("BwmsAusente", &bin));
        assert!(!registrada_em("", &bin));
    }

    #[test]
    fn qualquer_um_dos_binarios_e_nas_pontas() {
        let bins = vec![b"Bwms".to_vec(), b"plugin\0BwmsDoPlugin".to_vec()];
        assert!(registrada_em("BwmsDoPlugin", &bins), "nome no fim do segundo binário");
        assert!(registrada_em("Bwms", &bins), "nome do tamanho do binário inteiro");
        assert!(!registrada_em("BwmsMaiorQueOBinario", &bins[..1]));
        assert!(!registrada_em("x", &[]));
    }

    #[test]
    fn declaradas_com_modificadores_e_espacos() {
        let texto = "native func BwmsGlobal() -> Bool\n\
                     \x20 native func BwmsIndentado(x: Int32)\n\
                     \tnative func BwmsTab()\n\
                     public static native func BwmsEstatica() -> String;\n\
                     public native func BwmsPublica()\n\
                     \x20   public native func MetodoDeClasse() -> CName\n\
                     // native func BwmsComentada()\n\
                     //native func BwmsComentada2()\n\
                     @addMethod(X) public native func BwmsAnotada()\n\
                     public  native func BwmsDoisEspacosAntes()\n\
                     func BwmsNaoNative()\n\
                     native funcBwmsColado()\n\
                     native func (\n\
                     native func BwmsCrlf()\r\n";
        assert_eq!(nomes(texto), [
            "BwmsGlobal", "BwmsIndentado", "BwmsTab", "BwmsEstatica", "BwmsPublica",
            "MetodoDeClasse", "BwmsAnotada", "BwmsDoisEspacosAntes", "BwmsCrlf",
        ]);
    }

    #[test]
    fn espaco_a_mais_antes_do_nome_ainda_e_o_nome() {
        // Espaço a mais ou tab depois de `func` é redscript válido: o nome é o identificador que vem depois, nunca o resto da linha.
        assert_eq!(nomes("native func  BwmsDois()\nnative func\tBwmsTab()"), ["BwmsDois", "BwmsTab"]);
    }

    #[test]
    fn add_method_preserva_dono_com_ou_sem_quebra_de_linha() {
        let texto = "@addMethod(inkActionName) public native func MetodoSemRegistro()\n\
                     @addMethod(inkUserData)\n\
                     // O método abaixo pertence à classe da anotação.\n\
                     public native func GetWorldWidgetComponent()\n\
                     @addMethod(OutroAlvo)\n\
                     public func MetodoRedscript() {}\n\
                     native func Global()";
        assert_eq!(declaradas_em(texto), [
            NativeDeclarada { linha: 1, dono: Some("inkActionName"), nome: "MetodoSemRegistro" },
            NativeDeclarada { linha: 4, dono: Some("inkUserData"), nome: "GetWorldWidgetComponent" },
            NativeDeclarada { linha: 7, dono: None, nome: "Global" },
        ]);
    }

    #[test]
    fn linha_e_dono_de_cada_declaracao() {
        let texto = "module Plugin\n\
                     \n\
                     native func NaoRegistrada()\n\
                     public native class Cliente extends IScriptable {\n\
                     \x20 native func Conectar() -> Bool\n\
                     }\n\
                     \x20 native func DepoisDaClasse()\n\
                     class Uma { }\n\
                     \tnative func NaUma()\n\
                     public static native func Global()\n";
        assert_eq!(
            declaradas_em(texto),
            [
                NativeDeclarada { linha: 3, dono: None, nome: "NaoRegistrada" },
                NativeDeclarada { linha: 5, dono: Some("Cliente"), nome: "Conectar" },
                NativeDeclarada { linha: 7, dono: None, nome: "DepoisDaClasse" },
                NativeDeclarada { linha: 9, dono: None, nome: "NaUma" },
                NativeDeclarada { linha: 10, dono: None, nome: "Global" },
            ]
        );
    }

    #[test]
    fn le_comentarios_e_quebras_como_o_compilador() {
        let texto = concat!(
            "/*\n",
            "native func Comentada()\n",
            "*/ /* comentário /* aninhado */ native func OutraComentada() */ public  native\tfunc Global()\n",
            "public class Dono {\n",
            "public /* comentário */ native\n",
            "func Metodo()\n",
            "func Outro() { let texto = s\"\\(StrLen(\"/* native func Fantasma() */\"))\"; }\n",
            "}\n",
            "@addMethod(Dono)\n",
            "/* comentário antes do método */\n",
            "native\n",
            "func Extensao()\n",
        );
        assert_eq!(declaradas_em(texto), [
            NativeDeclarada { linha: 3, dono: None, nome: "Global" },
            NativeDeclarada { linha: 5, dono: Some("Dono"), nome: "Metodo" },
            NativeDeclarada { linha: 11, dono: Some("Dono"), nome: "Extensao" },
        ]);
    }

    #[test]
    fn metodos_do_mod_settings_usam_o_dono_na_conferencia() {
        let fontes = "public native class ModSettings extends IScriptable {\r\n    public native static func GetInstance() -> ref<ModSettings>;\r\n    public static native func AcceptChanges();\r\n}\r\n";
        let metodos = declaradas_em(fontes);
        assert_eq!(metodos.iter().map(|m| (m.dono, m.nome)).collect::<Vec<_>>(), [
            (Some("ModSettings"), "GetInstance"),
            (Some("ModSettings"), "AcceptChanges"),
        ]);
        let outros = vec![b"ConfigManagerGetInstance".to_vec(), b"ModSettings".to_vec()];
        assert!(!dono_e_nome_registrados(Some("ModSettings"), "GetInstance", &outros));
        assert!(!dono_e_nome_no_jogo(Some("ModSettings"), "GetInstance", b"\0ConfigManager\0GetInstance\0"));
        assert!(dono_e_nome_registrados(Some("ModSettings"), "GetInstance", &[b"ModSettingsGetInstance".to_vec()]));
    }
}
