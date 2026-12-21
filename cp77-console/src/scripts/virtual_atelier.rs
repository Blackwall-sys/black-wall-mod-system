//! Compatibilidade do Virtual Atelier nas fontes que o BWMS passa ao compilador.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

mod compras;

const ARQUIVO_CARRINHO: &str = "VirtualAtelierCartManager.reds";
const ARQUIVO_LOJA: &str = "VirtualStoreController.reds";
const ARQUIVO_CONFIG: &str = "Config.reds";
const ARQUIVO_PREVIA: &str = "VirtualAtelierPreviewManager.reds";
const FONTE_CONFIG_CONHECIDA: u64 = 0xe22b_4987_2bde_02dd;
const CLASSE_CARRINHO: &str = "public class VirtualAtelierCartManager extends ScriptableSystem {";
const GET_INSTANCE: &str = r#"
  public static func GetInstance(gi: GameInstance) -> ref<VirtualAtelierCartManager> {
    let system: ref<VirtualAtelierCartManager> = GameInstance.GetScriptableSystemsContainer(gi).Get(n"VirtualAtelier.Systems.VirtualAtelierCartManager") as VirtualAtelierCartManager;
    return system;
  }
"#;
const ON_PLAYER_ATTACH: &str = r#"
  private func OnPlayerAttach(request: ref<PlayerAttachRequest>) {
    this.player = GameInstance.GetPlayerSystem(this.GetGameInstance()).GetLocalPlayerMainGameObject() as PlayerPuppet;
    this.transactionSystem = GameInstance.GetTransactionSystem(this.GetGameInstance());
    this.inventoryManager = GameInstance.GetInventoryManager(this.player.GetGame());
    this.cart = new VirtualAtelierCart();
    this.cart.Init();
    this.RefreshCurrentBalances();
    this.FillExcludeTags();
  }
"#;
const ATRIBUICAO_DO_SALDO: &str = "    this.currentPlayerMoney = this.transactionSystem.GetItemQuantity(this.player, MarketSystem.Money());\n";
const LEITOR_DO_SALDO: &str = "  public final func GetCurrentPlayerMoney() -> Int32 {\n    return this.currentPlayerMoney;\n  }\n";
const PURCHASE_GOODS: &str = "PurchaseGoods(cartItems: array<ref<VirtualCartItem>>) -> Void";
const DEBITO_DO_CARRINHO: &str = "    this.transactionSystem.RemoveItemByTDBID(this.player, t\"Items.money\", this.GetCurrentGoodsPrice());\n    this.ClearCart();\n";
const CONFIRMACAO_DA_COMPRA: &str = r#"
  protected cb func OnPurchaseConfirmationPopupClosed(data: ref<inkGameNotificationData>) {
    let resultData: ref<GenericMessageNotificationCloseData> = data as GenericMessageNotificationCloseData;
    if Equals(resultData.result, GenericMessageNotificationResult.Confirm) {
      this.cartManager.PurchaseGoods(this.cartManager.GetCurrentGoods());
      this.allItemsAdded = false;
      this.RefreshCartControls();
      this.RefreshMoneyLabels();
      this.RefreshVirtualItemState();
      this.PlaySound(n"Item", n"OnBuy");
    };

    this.popupToken = null;
  }
"#;

// Estes métodos são usados depois que a tela guarda a referência do manager.
const OPERACOES_DO_CARRINHO: &[(&str, &str)] = &[
    ("AddToCart(stockItem: ref<VirtualStockItem>, purchaseAmount: Int32) -> Bool", "return false;"),
    ("RemoveFromCart(stockItem: ref<VirtualStockItem>) -> Bool", "return false;"),
    ("IsAddedToCart(itemID: ItemID, quantity: Int32) -> Bool", "return false;"),
    ("IsStockAddedToCart(stockItem: ref<VirtualStockItem>) -> Bool", "return false;"),
    ("GetAddedQuantity(itemID: ItemID, quantity: Int32) -> Int32", "return 0;"),
    ("GetAddedStockQuantity(stockItem: ref<VirtualStockItem>) -> Int32", "return 0;"),
    ("GetCartSize() -> Int32", "return 0;"),
    ("ClearCart() -> Void", "return;"),
    ("GetCurrentGoods() -> array<ref<VirtualCartItem>>", "let empty: array<ref<VirtualCartItem>>; return empty;"),
    ("SyncCurrentBalances() -> Void", "return;"),
    (PURCHASE_GOODS, "return;"),
    ("GetCurrentPlayerMoney() -> Int32", "return 0;"),
    ("GetCurrentGoodsPrice() -> Int32", "return 0;"),
    ("GetCurrentGoodsWeight() -> Float", "return 0.0;"),
    ("GetCurrentGoodsQuantity() -> Int32", "return 0;"),
];

fn ajustar(texto: &str) -> Option<String> {
    let texto = texto.replace("\r\n", "\n");
    if !texto.starts_with("module VirtualAtelier.Systems\n") || !texto.contains(CLASSE_CARRINHO)
        || texto.contains("BwmsEnsureCart")
        || texto.matches(GET_INSTANCE).count() != 1
        || texto.matches(ON_PLAYER_ATTACH).count() != 1
    {
        return None;
    }
    // Alterações fora destes métodos não invalidam a ponte. Se o Atelier mudar a inicialização,
    // deixamos a implementação do mod, inclusive qualquer efeito novo do OnPlayerAttach.
    let (antes, resto) = texto.split_once(GET_INSTANCE)?;
    let (entre, depois) = resto.split_once(ON_PLAYER_ATTACH)?;
    let acesso = GET_INSTANCE.replace("    return system;", r#"    if IsDefined(system) {
      system.BwmsEnsureCart(gi);
    };
    return system;"#);
    let preparo = r#"
  private func OnPlayerAttach(request: ref<PlayerAttachRequest>) {
    this.BwmsEnsureCart(this.GetGameInstance());
  }

  private final func BwmsCartReady() -> Bool {
    // A tela pode manter o manager depois de o jogador mudar.
    return this.BwmsEnsureCart(this.GetGameInstance());
  }

  private final func BwmsEnsureCart(gi: GameInstance) -> Bool {
    let players: ref<PlayerSystem> = GameInstance.GetPlayerSystem(gi);
    if !IsDefined(players) {
      return false;
    };
    let owner: ref<PlayerPuppet> = players.GetLocalPlayerMainGameObject() as PlayerPuppet;
    if !IsDefined(owner) {
      return false;
    };
    let transactions: ref<TransactionSystem> = GameInstance.GetTransactionSystem(gi);
    let inventory: ref<InventoryManager> = GameInstance.GetInventoryManager(owner.GetGame());
    if !IsDefined(transactions) || !IsDefined(inventory) {
      return false;
    };
    if this.player == owner && this.transactionSystem == transactions
      && this.inventoryManager == inventory && IsDefined(this.cart) {
      return true;
    };
    this.player = owner;
    this.transactionSystem = transactions;
    this.inventoryManager = inventory;
    this.cart = new VirtualAtelierCart();
    this.cart.Init();
    this.RefreshCurrentBalances();
    this.FillExcludeTags();
    return true;
  }
"#;
    let mut ajustado = format!("{antes}{acesso}{entre}{preparo}{depois}");
    if ajustado.matches(LEITOR_DO_SALDO).count() == 1 && ajustado.matches(ATRIBUICAO_DO_SALDO).count() == 1 {
        let leitor = LEITOR_DO_SALDO.replace("    return this.currentPlayerMoney;",
            "    this.BwmsRefreshPlayerMoney();\n    return this.currentPlayerMoney;");
        let leitor = format!("{leitor}\n  private final func BwmsRefreshPlayerMoney() -> Void {{\n{ATRIBUICAO_DO_SALDO}  }}\n");
        ajustado = ajustado.replacen(ATRIBUICAO_DO_SALDO, "    this.BwmsRefreshPlayerMoney();\n", 1);
        ajustado = ajustado.replacen(LEITOR_DO_SALDO, &leitor, 1);
    }
    let compra_ajustada = if let Some(compra) = compras::ajustar_carrinho(&ajustado) {
        ajustado = compra.replacen("    this.player = owner;\n",
            "    if this.bwmsCompraEmCurso { return false; };\n    this.player = owner;\n", 1);
        true
    } else {
        false
    };
    for (assinatura, retorno) in OPERACOES_DO_CARRINHO {
        let abertura = format!("  public final func {assinatura} {{\n");
        if ajustado.matches(&abertura).count() == 1 {
            let mut checagem = format!("{abertura}    if !this.BwmsCartReady() {{ {retorno} }};\n");
            if compra_ajustada && (assinatura.starts_with("AddToCart(") || assinatura.starts_with("RemoveFromCart(") || assinatura.starts_with("ClearCart(")) {
                checagem.push_str(&format!("    if this.bwmsCompraEmCurso {{ {retorno} }};\n"));
            }
            if *assinatura == PURCHASE_GOODS && ajustado.matches(DEBITO_DO_CARRINHO).count() == 1 {
                checagem.push_str(r#"    this.RefreshCurrentBalances();
    let bwmsPrice: Int32 = this.currentGoodsPrice;
    if this.cart.GetSize() == 0 || bwmsPrice < 0 || this.currentPlayerMoney < bwmsPrice {
      return;
    };
"#);
                let debito = DEBITO_DO_CARRINHO.replace("this.GetCurrentGoodsPrice()", "bwmsPrice");
                ajustado = ajustado.replacen(DEBITO_DO_CARRINHO, &debito, 1);
            }
            ajustado = ajustado.replacen(&abertura, &checagem, 1);
        }
    }
    Some(ajustado)
}

fn ajustar_loja(texto: &str) -> Option<String> {
    let texto = texto.replace("\r\n", "\n");
    if !texto.starts_with("module VirtualAtelier.UI\n") || texto.matches(CONFIRMACAO_DA_COMPRA).count() != 1 {
        return None;
    }
    let original = "      this.cartManager.PurchaseGoods(this.cartManager.GetCurrentGoods());\n";
    let substituicao = r#"      this.cartManager.SyncCurrentBalances();
      let price: Int32 = this.cartManager.GetCurrentGoodsPrice();
      if this.cartManager.GetCartSize() == 0 || price < 0 || price > this.cartManager.GetCurrentPlayerMoney() {
        this.popupToken = null;
        this.RefreshCartControls();
        this.RefreshMoneyLabels();
        if price > this.cartManager.GetCurrentPlayerMoney() && IsDefined(this.player) {
          let notification: ref<UIMenuNotificationEvent> = new UIMenuNotificationEvent();
          notification.m_notificationType = UIMenuNotificationType.VNotEnoughMoney;
          GameInstance.GetUISystem(this.player.GetGame()).QueueEvent(notification);
        };
        return;
      };
      this.cartManager.PurchaseGoods(this.cartManager.GetCurrentGoods());
      if this.cartManager.GetCartSize() != 0 {
        this.popupToken = null;
        this.RefreshCartControls();
        this.RefreshMoneyLabels();
        return;
      };
"#;
    let callback = CONFIRMACAO_DA_COMPRA
        .replace("if Equals(resultData.result, GenericMessageNotificationResult.Confirm)",
            "if IsDefined(resultData) && IsDefined(this.cartManager) && Equals(resultData.result, GenericMessageNotificationResult.Confirm)")
        .replace(original, substituicao);
    Some(texto.replacen(CONFIRMACAO_DA_COMPRA, &callback, 1))
}

const CLASSE_PREVIA: &str = "module VirtualAtelier.Systems\n\npublic class VirtualAtelierPreviewManager extends ScriptableSystem {\n";
const EQUIPAR_PREVIA: &str = "  public func EquipItem(itemID: ItemID) -> Void {\n";
const AVATAR_PREVIA: &str = "    let puppet: ref<gamePuppet> = this.GetGamePuppet();\n";
const GUARDAS_PREVIA: &str = r#"    if !IsDefined(puppet) || !IsDefined(this.compatibilityHelper) {
      return;
    };
"#;
const ARMAS_PREVIA: &str = r#"    if this.isVirtualStorePreview && RPGManager.IsItemWeapon(itemID) {
      if IsDefined(this.weaponPreview) && !this.weaponPreview.GetIsEquipped(itemID) {
        this.weaponPreview.ToggleItem(itemID);
      };
      return;
    };
"#;
const ANEXACAO_PREVIA_CONHECIDA: &str = r#"    let placementSlot: TweakDBID = this.compatibilityHelper.GetAtelierPlacementSlot(itemID);

    let currentItemInSlot: ItemID = this.transactionSystem.GetItemInSlot(puppet, placementSlot).GetItemID();
    if this.GetIsEquipped(currentItemInSlot) {
      this.UnequipItem(currentItemInSlot);
    };

    this.transactionSystem.GiveItem(puppet, itemID, 1);
    this.transactionSystem.AddItemToSlot(puppet, placementSlot, itemID);
    ArrayPush(this.givenItems, itemID);"#;
const ANEXACAO_PREVIA_PROTEGIDA: &str = r#"    if !IsDefined(puppet) || !IsDefined(this.compatibilityHelper) || !IsDefined(this.transactionSystem) || !ItemID.IsValid(itemID) || this.GetIsEquipped(itemID) {
      return;
    };
    let placementSlot: TweakDBID = this.compatibilityHelper.GetAtelierPlacementSlot(itemID);
    if !TDBID.IsValid(placementSlot) {
      return;
    };
    let current: ref<ItemObject> = this.transactionSystem.GetItemInSlot(puppet, placementSlot);
    let previous: ItemID;
    if IsDefined(current) {
      previous = current.GetItemID();
    };
    let replacing: Bool = IsDefined(current) && this.GetIsEquipped(previous);
    let quantityBefore: Int32 = this.transactionSystem.GetItemQuantity(puppet, itemID);
    let given: Bool = this.transactionSystem.GiveItem(puppet, itemID, 1);
    if !given || this.transactionSystem.GetItemQuantity(puppet, itemID) <= quantityBefore {
      this.BwmsUndoPreviewGive(puppet, itemID, quantityBefore);
      return;
    };
    if replacing && !this.transactionSystem.RemoveItemFromSlot(puppet, placementSlot, true) {
      this.BwmsUndoPreviewGive(puppet, itemID, quantityBefore);
      return;
    };
    if !this.transactionSystem.AddItemToSlot(puppet, placementSlot, itemID) {
      this.BwmsUndoPreviewGive(puppet, itemID, quantityBefore);
      if replacing && !this.transactionSystem.AddItemToSlot(puppet, placementSlot, previous) {
        this.BwmsRemovePreviewItem(puppet, previous);
      };
      return;
    };
    if replacing {
      this.BwmsRemovePreviewItem(puppet, previous);
    };
    ArrayPush(this.givenItems, itemID);"#;
const LIMPAR_UNIDADE_PREVIA: &str = r#"
  private final func BwmsUndoPreviewGive(puppet: ref<gamePuppet>, itemID: ItemID, quantityBefore: Int32) -> Void {
    if this.transactionSystem.GetItemQuantity(puppet, itemID) > quantityBefore {
      this.transactionSystem.RemoveItem(puppet, itemID, 1);
    };
  }

  private final func BwmsRemovePreviewItem(puppet: ref<gamePuppet>, itemID: ItemID) -> Void {
    this.transactionSystem.RemoveItem(puppet, itemID, 1);
    ArrayRemove(this.givenItems, itemID);
  }
"#;

fn ajustar_previa(texto: &str) -> Option<String> {
    let texto = texto.replace("\r\n", "\n");
    if !texto.starts_with(CLASSE_PREVIA) || texto.contains("BwmsUndoPreviewGive") {
        return None;
    }
    let (antes, resto) = texto.split_once(EQUIPAR_PREVIA)?;
    let (corpo, depois) = resto.split_once("\n  }\n")?;
    // As duas fontes conhecidas diferem na rota de armas, que deve continuar à frente.
    let inicio = corpo.strip_suffix(ANEXACAO_PREVIA_CONHECIDA)?;
    let armas = if inicio == AVATAR_PREVIA {
        ""
    } else if inicio.strip_prefix(ARMAS_PREVIA)?.strip_prefix(AVATAR_PREVIA)? == GUARDAS_PREVIA {
        ARMAS_PREVIA
    } else {
        return None;
    };
    Some(format!("{antes}{EQUIPAR_PREVIA}{armas}{AVATAR_PREVIA}{ANEXACAO_PREVIA_PROTEGIDA}\n  }}\n{LIMPAR_UNIDADE_PREVIA}{depois}"))
}

pub(super) struct FontesTemporarias {
    pub(super) pasta: PathBuf,
    originais: Vec<(PathBuf, PathBuf)>,
}

impl Drop for FontesTemporarias {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.pasta);
    }
}

pub(super) fn ajustes_diretos(scripts: &[PathBuf]) -> Vec<(PathBuf, String)> {
    scripts.iter().filter_map(|p| Some((p.clone(), ajustar_arquivo(p)?))).collect()
}

fn ajustar_arquivo(caminho: &Path) -> Option<String> {
    match caminho.file_name()?.to_str()? {
        ARQUIVO_CARRINHO => ajustar(&fs::read_to_string(caminho).ok()?),
        ARQUIVO_LOJA => ajustar_loja(&fs::read_to_string(caminho).ok()?),
        ARQUIVO_PREVIA => ajustar_previa(&fs::read_to_string(caminho).ok()?),
        ARQUIVO_CONFIG => {
            let texto = fs::read_to_string(caminho).ok()?.replace("\r\n", "\n");
            if bwms_primitives::fnv1a64(texto.as_bytes()) != FONTE_CONFIG_CONHECIDA {
                return None;
            }
            // As duas variantes condicionais de Get criam uma instância nova sem registrar listener.
            Some(texto.replace("    return instance;\n", "    BwmsRestoreModSettings(instance);\n    return instance;\n"))
        }
        _ => super::equipment_ex::ajustar_arquivo(caminho),
    }
}

impl FontesTemporarias {
    fn criar(red4: &Path) -> io::Result<Self> {
        static SEQUENCIA: AtomicU64 = AtomicU64::new(0);
        loop {
            let n = SEQUENCIA.fetch_add(1, Ordering::Relaxed);
            let pasta = red4.join(format!(".bwms-fontes-{}-{n}", std::process::id()));
            match fs::create_dir(&pasta) {
                Ok(()) => return Ok(Self { pasta, originais: Vec::new() }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
    }

    pub(super) fn preparar(
        red4: &Path, scripts: &Path, diretos: &[(PathBuf, String)], caminhos: &mut [PathBuf], lista_completa: bool, _teste_de_compra: bool,
    ) -> io::Result<Option<Self>> {
        let mut ajustes: Vec<_> = caminhos.iter().enumerate().filter_map(|(i, p)| {
            let texto = diretos.iter().find(|(original, _)| original == p).map(|(_, texto)| texto.clone()).or_else(|| ajustar_arquivo(p))?;
            Some((i, texto))
        }).collect();
        // Os métodos de compra adicionais só existem junto do carrinho reconhecido.
        if ajustes.iter().any(|(i, texto)| caminhos[*i].file_name().is_some_and(|nome| nome == ARQUIVO_CARRINHO)
            && texto.contains(compras::CHECKOUT)) {
            for (i, texto) in &mut ajustes {
                if caminhos[*i].file_name().is_some_and(|nome| nome == ARQUIVO_LOJA) {
                    compras::ajustar_loja(texto);
                    #[cfg(feature = "devtools")]
                    if _teste_de_compra {
                        compras::adicionar_teste_de_compra(texto);
                    }
                }
            }
        }
        if ajustes.is_empty() && !lista_completa {
            return Ok(None);
        }
        let mut temporarias = Self::criar(red4)?;
        if lista_completa {
            // A lista explícita substitui a varredura normal, evitando carregar o arquivo original duas vezes.
            fs::create_dir(temporarias.pasta.join("scripts"))?;
            fs::create_dir_all(scripts.with_file_name("logs"))?;
            for nome in ["cache", "config", "logs"] {
                std::os::unix::fs::symlink(scripts.with_file_name(nome), temporarias.pasta.join(nome))?;
            }
        }
        for (i, texto) in ajustes {
            let pasta = temporarias.pasta.join(i.to_string());
            fs::create_dir(&pasta)?;
            let nome = caminhos[i].file_name().ok_or(io::ErrorKind::InvalidInput)?;
            let copia = pasta.join(nome);
            fs::write(&copia, texto)?;
            temporarias.originais.push((copia.clone(), std::mem::replace(&mut caminhos[i], copia)));
        }
        Ok(Some(temporarias))
    }

    pub(super) fn ajustou_virtual_atelier(&self) -> bool {
        self.originais.iter().any(|(_, p)| !super::equipment_ex::arquivo_do_popup(p))
    }

    pub(super) fn ajustou_equipment_ex(&self) -> bool {
        self.originais.iter().any(|(_, p)| super::equipment_ex::arquivo_do_popup(p))
    }

    pub(super) fn originais(&self) -> &[(PathBuf, PathBuf)] {
        &self.originais
    }

    pub(super) fn restaurar_caminhos(&self, mut saida: String) -> String {
        for (copia, original) in &self.originais {
            if let (Some(copia), Some(original)) = (copia.to_str(), original.to_str()) {
                saida = saida.replace(copia, original);
            }
        }
        saida
    }
}

#[cfg(test)]
mod testes {
    use super::{ajustar, ajustar_loja, CLASSE_CARRINHO, CONFIRMACAO_DA_COMPRA, DEBITO_DO_CARRINHO, GET_INSTANCE, ON_PLAYER_ATTACH, OPERACOES_DO_CARRINHO, PURCHASE_GOODS, LEITOR_DO_SALDO, ATRIBUICAO_DO_SALDO};

    #[test]
    fn previa_so_registra_item_apos_anexacao_e_so_remove_unidade_adicionada() {
        use super::{ajustar_previa, ANEXACAO_PREVIA_CONHECIDA, ARMAS_PREVIA, AVATAR_PREVIA, CLASSE_PREVIA, EQUIPAR_PREVIA, GUARDAS_PREVIA};
        let fonte = format!("{CLASSE_PREVIA}{EQUIPAR_PREVIA}{ARMAS_PREVIA}{AVATAR_PREVIA}{GUARDAS_PREVIA}{ANEXACAO_PREVIA_CONHECIDA}\n  }}\n}}\n");
        let ajustada = ajustar_previa(&fonte).unwrap();
        assert!(ajustada.contains(ARMAS_PREVIA));
        let (dar, anexar) = ajustada.split_once("if !this.transactionSystem.AddItemToSlot(puppet, placementSlot, itemID)").unwrap();
        let erro_de_entrega = dar.find("if !given || this.transactionSystem.GetItemQuantity(puppet, itemID) <= quantityBefore").unwrap();
        let tirar_previa_anterior = dar.find("if replacing && !this.transactionSystem.RemoveItemFromSlot(puppet, placementSlot, true)").unwrap();
        assert!(erro_de_entrega < tirar_previa_anterior);
        assert!(dar[tirar_previa_anterior..].contains("this.BwmsUndoPreviewGive(puppet, itemID, quantityBefore);\n      return;"));
        let (falha, depois) = anexar.split_once("ArrayPush(this.givenItems, itemID)").unwrap();
        assert!(falha.contains("if replacing && !this.transactionSystem.AddItemToSlot(puppet, placementSlot, previous)"));
        assert!(falha.contains("this.BwmsRemovePreviewItem(puppet, previous);\n      };\n      return;"));
        assert!(depois.contains("if this.transactionSystem.GetItemQuantity(puppet, itemID) > quantityBefore {\n      this.transactionSystem.RemoveItem(puppet, itemID, 1);"));
        assert!(depois.contains("this.transactionSystem.RemoveItem(puppet, itemID, 1);\n    ArrayRemove(this.givenItems, itemID);"));
        assert!(ajustar_previa(&ajustada).is_none());
        assert!(ajustar_previa(&fonte.replace("this.GetIsEquipped(currentItemInSlot)", "this.IsCustomPreview(currentItemInSlot)")).is_none());
    }

    #[test]
    #[ignore = "requer uma cópia de r6 com o Virtual Atelier e o SCC"]
    fn previa_real_chega_ao_scc_pela_lista_de_fontes() {
        use super::super::{carregador, compilacao_no_lancamento};
        use std::path::{Path, PathBuf};

        let jogo = PathBuf::from(std::env::var_os("BWMS_PROVA_PREVIA_JOGO").expect("informe a pasta isolada do jogo"));
        let scc = PathBuf::from(std::env::var_os("BWMS_PROVA_PREVIA_SCC").expect("informe o SCC"));
        let (scripts, red4) = (jogo.join("r6/scripts"), jogo.join("red4ext"));
        std::fs::create_dir_all(&red4).unwrap();
        let fontes = compilacao_no_lancamento::fontes(&scripts, &[], &Default::default());
        let (mods, _) = carregador::mods_extras(&jogo, "", &Default::default());
        let extras = carregador::permitidos(&mods, &[]);
        let original = fontes.scripts.iter().chain(&extras)
            .find(|p| p.file_name().is_some_and(|nome| nome == super::ARQUIVO_PREVIA)).unwrap();
        let conteudo_original = std::fs::read(original).unwrap();
        let diretos = super::ajustes_diretos(&fontes.scripts);
        let lista = carregador::preparar_lista_do_passe(&red4, &scripts, &fontes.ordem_do_scc, &diretos, &extras, false).unwrap();
        let caminhos = std::fs::read_to_string(lista.caminho.as_ref().expect("lista das fontes do passe")).unwrap();
        let ajustado = caminhos.lines().map(Path::new)
            .find(|p| p.file_name().is_some_and(|nome| nome == super::ARQUIVO_PREVIA)).unwrap();
        assert_ne!(ajustado, original.as_path());
        let texto = std::fs::read_to_string(ajustado).unwrap();
        assert!(texto.contains("if !this.transactionSystem.AddItemToSlot(puppet, placementSlot, itemID)"));
        assert!(texto.contains("if replacing && !this.transactionSystem.AddItemToSlot(puppet, placementSlot, previous)"));
        let carrinho = caminhos.lines().map(Path::new)
            .find(|p| p.file_name().is_some_and(|nome| nome == super::ARQUIVO_CARRINHO)).unwrap();
        let loja = caminhos.lines().map(Path::new)
            .find(|p| p.file_name().is_some_and(|nome| nome == super::ARQUIVO_LOJA)).unwrap();
        let carrinho_ajustado = std::fs::read_to_string(carrinho).unwrap();
        let loja_ajustada = std::fs::read_to_string(loja).unwrap();
        assert!(carrinho_ajustado.contains(super::compras::CHECKOUT));
        assert!(loja_ajustada.contains("this.cartManager.BwmsCompraDoCarrinho()"));
        assert!(loja_ajustada.contains("this.cartManager.BwmsCompraDireta("));
        let teste_de_compra = cfg!(feature = "devtools")
            && fontes.scripts.iter().any(|p| p.file_name().is_some_and(|nome| nome == "bwms-telas-de-mod-teste.reds"));
        assert_eq!(loja_ajustada.matches("cb func OnBwmsAtelierCompraTeste(").count(), usize::from(teste_de_compra));

        assert_eq!(loja_ajustada.matches(".lojaDaCompra = this;").count(), usize::from(teste_de_compra));

        let resultado = carregador::comando_do_scc(&scc, &lista.scripts, lista.caminho.as_deref()).output().unwrap();
        let log = String::from_utf8_lossy(&resultado.stdout);
        eprintln!("{}\n{log}\n{}", ajustado.display(), String::from_utf8_lossy(&resultado.stderr));
        assert!(resultado.status.success() && !log.contains("[ERROR"));
        for saida in [&resultado.stdout, &resultado.stderr] {
            let saida = String::from_utf8_lossy(saida);
            assert!(!saida.lines().any(|linha| linha.contains("this cast cannot succeed") && linha.contains("VirtualStoreController")));
        }
        assert_eq!(std::fs::read(original).unwrap(), conteudo_original);
    }

    #[test]
    fn operacoes_do_carrinho_repetem_o_preparo_se_o_jogador_ainda_nao_estava_pronto() {
        let metodos = OPERACOES_DO_CARRINHO.iter().map(|(assinatura, _)| {
            format!("  public final func {assinatura} {{\n    // corpo original\n  }}\n")
        }).collect::<String>();
        let fonte = format!("module VirtualAtelier.Systems\n{CLASSE_CARRINHO}\n{GET_INSTANCE}{ON_PLAYER_ATTACH}{metodos}}}\n");
        let ajustado = ajustar(&fonte).unwrap();
        assert_eq!(ajustado.matches("if !this.BwmsCartReady()").count(), OPERACOES_DO_CARRINHO.len());
        assert_eq!(ajustado.matches("// corpo original").count(), OPERACOES_DO_CARRINHO.len());
        assert!(ajustado.contains("return this.BwmsEnsureCart(this.GetGameInstance());"));
        assert_eq!(ajustado.matches("this.cart = new VirtualAtelierCart();").count(), 1);
        let (_, preparo) = ajustado.split_once("private final func BwmsEnsureCart").expect("preparo");
        let (antes_das_transacoes, _) = preparo.split_once("let transactions:").expect("sistema de transações");
        assert!(antes_das_transacoes.contains("GetLocalPlayerMainGameObject()"));
        assert!(preparo.contains("this.player == owner && this.transactionSystem == transactions"));
        assert!(preparo.contains("GetInventoryManager(owner.GetGame())"));
    }

    #[test]
    fn leitura_do_saldo_reconsulta_o_jogador_depois_de_preparar_o_carrinho() {
        let fonte = format!("module VirtualAtelier.Systems\n{CLASSE_CARRINHO}\n{GET_INSTANCE}{ON_PLAYER_ATTACH}{LEITOR_DO_SALDO}\n  private final func RefreshCurrentBalances() -> Void {{\n{ATRIBUICAO_DO_SALDO}  }}\n}}\n");
        let ajustado = ajustar(&fonte).unwrap();
        assert!(ajustado.contains("if !this.BwmsCartReady() { return 0; };\n    this.BwmsRefreshPlayerMoney();\n    return this.currentPlayerMoney;"));
        assert!(ajustado.contains("func RefreshCurrentBalances() -> Void {\n    this.BwmsRefreshPlayerMoney();"));
        assert_eq!(ajustado.matches(ATRIBUICAO_DO_SALDO).count(), 1);
        let personalizado = fonte.replace(ATRIBUICAO_DO_SALDO, "    this.currentPlayerMoney = this.GetSaldoPersonalizado();\n");
        assert!(!ajustar(&personalizado).unwrap().contains("BwmsRefreshPlayerMoney"));
    }

    #[test]
    fn compra_revalida_saldo_antes_de_entregar_e_usa_o_total_validado_no_debito() {
        let fonte = format!(
            "module VirtualAtelier.Systems\n{CLASSE_CARRINHO}\n{GET_INSTANCE}{ON_PLAYER_ATTACH}\n  public final func {PURCHASE_GOODS} {{\n    this.transactionSystem.GiveItem();\n{DEBITO_DO_CARRINHO}  }}\n}}\n"
        );
        let carrinho = ajustar(&fonte).unwrap();
        let (antes, depois) = carrinho.split_once("    this.transactionSystem.GiveItem();").unwrap();
        assert!(antes.contains("this.currentPlayerMoney < bwmsPrice"));
        assert!(depois.contains("t\"Items.money\", bwmsPrice"));

        let loja = ajustar_loja(&format!("module VirtualAtelier.UI\n{CONFIRMACAO_DA_COMPRA}")).unwrap();
        let (antes, depois) = loja.split_once("this.cartManager.PurchaseGoods(").unwrap();
        assert!(antes.contains("this.cartManager.SyncCurrentBalances();"));
        assert!(antes.contains("UIMenuNotificationType.VNotEnoughMoney"));
        assert!(depois.find("if this.cartManager.GetCartSize() != 0").unwrap() < depois.find("OnBuy").unwrap());
        assert!(ajustar_loja(&loja).is_none());
    }

    #[test]
    #[ignore = "requer o controlador da loja de uma instalação do Virtual Atelier"]
    fn preparar_a_confirmacao_na_fonte_real() {
        let origem = std::env::var_os("BWMS_ATELIER_LOJA").expect("informe o script original");
        let destino = std::env::var_os("BWMS_ATELIER_LOJA_AJUSTADA").expect("informe a saída da prova");
        let texto = std::fs::read_to_string(origem).unwrap();
        let ajustado = ajustar_loja(&texto).expect("o formato da confirmação instalado é reconhecido");
        assert!(ajustado.contains("price > this.cartManager.GetCurrentPlayerMoney()"));
        std::fs::write(destino, ajustado).unwrap();
    }

    #[test]
    #[ignore = "requer os scripts de uma instalação do Virtual Atelier"]
    fn preparar_o_carrinho_na_fonte_real() {
        let origem = std::env::var_os("BWMS_ATELIER_CARRINHO").expect("informe o script original");
        let destino = std::env::var_os("BWMS_ATELIER_AJUSTADO").expect("informe a saída da prova");
        let texto = std::fs::read_to_string(origem).unwrap();
        let ajustado = ajustar(&texto).expect("o formato do carrinho instalado é reconhecido");
        for (assinatura, retorno) in OPERACOES_DO_CARRINHO {
            let inicio = format!("  public final func {assinatura} {{\n");
            assert_eq!(ajustado.matches(&inicio).count(), 1, "{assinatura}");
            let corpo = ajustado.split_once(&inicio).unwrap().1.split_once("\n  }").unwrap().0;
            assert!(corpo.starts_with(&format!("    if !this.BwmsCartReady() {{ {retorno} }};\n")), "{assinatura}");
            assert_eq!(corpo.matches("if !this.BwmsCartReady()").count(), 1, "{assinatura}");
        }
        assert!(ajustado.contains(super::compras::CHECKOUT));
        assert!(ajustado.contains("!this.BwmsDebitar(Cast<Int32>(total))"));
        assert!(ajustado.contains("if !this.BwmsCartReady() { return 0; };\n    this.BwmsRefreshPlayerMoney();\n    return this.currentPlayerMoney;"));
        std::fs::write(destino, ajustado).unwrap();
    }

    #[test]
    fn carrinho_aceita_mudanca_local_fora_dos_metodos_ajustados() {
        let fonte = format!("module VirtualAtelier.Systems\n{CLASSE_CARRINHO}\n{GET_INSTANCE}{ON_PLAYER_ATTACH}\n  public func OutraFuncao() -> Int32 = 42\n}}\n");
        let adaptada = ajustar(&fonte.replace('\n', "\r\n")).expect("o restante da classe pode mudar");
        assert!(adaptada.contains("system.BwmsEnsureCart(gi);"));
        assert_eq!(adaptada.matches("this.cart = new VirtualAtelierCart();").count(), 1);
        assert!(adaptada.contains("public func OutraFuncao() -> Int32 = 42"));
        assert!(ajustar(&adaptada).is_none());
        let inicializacao_customizada = fonte.replace("    this.cart.Init();", "    this.cart.Init();\n    this.RestoreSavedCart();");
        assert!(ajustar(&inicializacao_customizada).is_none());
    }
}
