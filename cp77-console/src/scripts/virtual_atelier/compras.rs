//! Pagamento e entrega nas duas rotas de compra das fontes reconhecidas do Atelier.

const LIMITE: &str = "  private let maxQuantityPerBatch: Int32 = 1000;\n";
const CAMPOS: &str = "  private let bwmsCompraEmCurso: Bool;\n  private let bwmsDonoCompraIncerta: wref<PlayerPuppet>;\n";
pub(super) const CHECKOUT: &str = "public final func BwmsCompraDoCarrinho() -> Bool";

const COMPRA_ORIGINAL: &str = r#"  public final func PurchaseGoods(cartItems: array<ref<VirtualCartItem>>) -> Void {
    let cartItems: array<ref<VirtualCartItem>> = this.cart.GetCart();
    let itemID: ItemID;
    let itemData: ref<gameItemData>;
    let stockItem: ref<VirtualStockItem>;

    // Add items
    for cartItem in cartItems {
      let i: Int32 = 0;
      while i < cartItem.purchaseAmount {
        stockItem = cartItem.stockItem;
        itemID = ItemID.FromTDBID(stockItem.itemTDBID);
        itemData = this.inventoryManager.CreateBasicItemData(itemID, this.player);
        itemData.isVirtualItem = true;
        AtelierItemsHelper.ScaleItem(this.player, itemData, stockItem.quality);
        this.transactionSystem.GiveItem(this.player, itemID, stockItem.quantity);
        this.SaveOwnedItem(stockItem);
        i += 1;
      };
    };

    // Remove money
    this.transactionSystem.RemoveItemByTDBID(this.player, t"Items.money", this.GetCurrentGoodsPrice());
    this.ClearCart();
  }
"#;

const QUANTIDADE_ORIGINAL: &str = r#"  public final func GetBuyableAmountForStock(stockItem: ref<VirtualStockItem>) -> Int32 {
    if !IsDefined(stockItem) || stockItem.quantity <= 0 {
      return 0;
    };

    let price: Int32 = Cast<Int32>(stockItem.price);
    if price <= 0 {
      return 0;
    };

    let availableMoney: Int32 = this.GetCurrentPlayerMoney() - this.GetCurrentGoodsPrice();
    if availableMoney <= 0 {
      return 0;
    };

    let amount: Int32 = availableMoney / price / stockItem.quantity;
    return amount < this.maxQuantityPerBatch ? amount : this.maxQuantityPerBatch;
  }
"#;

const QUANTIDADE: &str = r#"  public final func GetBuyableAmountForStock(stockItem: ref<VirtualStockItem>) -> Int32 {
    if !this.BwmsCartReady() || !IsDefined(stockItem) || stockItem.quantity <= 0 || !(stockItem.price >= 0.0) {
      return 0;
    };
    let saldo: Int32 = this.GetCurrentPlayerMoney();
    let linha: ref<VirtualCartItem> = this.cart.GetStock(stockItem);
    let menor: Int32 = 0;
    let maior: Int32 = this.maxQuantityPerBatch;
    while menor < maior {
      let lotes: Int32 = menor + (maior - menor + 1) / 2;
      let total: Float = this.BwmsTotalComEstoque(stockItem, linha, lotes);
      if total >= 0.0 && total < 2147483648.0 && Cast<Int32>(total) <= saldo {
        menor = lotes;
      } else {
        maior = lotes - 1;
      };
    };
    return menor;
  }
"#;

const ACESSIVEL_ORIGINAL: &str = r#"  public final func PlayerHasEnoughMoneyForStock(stockItem: ref<VirtualStockItem>) -> Bool {
    if !IsDefined(stockItem) {
      return false;
    };

    let price: Int32 = Cast<Int32>(stockItem.price);
    let availableMoney: Int32 = this.GetCurrentPlayerMoney() - this.GetCurrentGoodsPrice();
    return availableMoney >= price;
  }
"#;

const ACESSIVEL: &str = r#"  public final func PlayerHasEnoughMoneyForStock(stockItem: ref<VirtualStockItem>) -> Bool {
    if !this.BwmsCartReady() || !IsDefined(stockItem) || stockItem.quantity <= 0 || !(stockItem.price >= 0.0) {
      return false;
    };
    let linha: ref<VirtualCartItem> = this.cart.GetStock(stockItem);
    let total: Float = this.BwmsTotalComEstoque(stockItem, linha, 1);
    return total >= 0.0 && total < 2147483648.0 && Cast<Int32>(total) <= this.GetCurrentPlayerMoney();
  }
"#;

const COMPRA: &str = r#"  public final func PurchaseGoods(cartItems: array<ref<VirtualCartItem>>) -> Void {
    this.BwmsCompraDoCarrinho();
  }

  public final func BwmsCompraDoCarrinho() -> Bool {
    if !this.BwmsIniciarCompra() {
      return false;
    };
    let comprou: Bool = this.BwmsComprarCarrinho();
    this.RefreshCurrentBalances();
    this.bwmsCompraEmCurso = false;
    return comprou;
  }

  private final func BwmsComprarCarrinho() -> Bool {
    let itens: array<ref<VirtualCartItem>> = this.cart.GetCart();
    if ArraySize(itens) == 0 {
      return false;
    };
    for linha in itens {
      if !IsDefined(linha) || !IsDefined(linha.stockItem) || linha.purchaseAmount <= 0
        || linha.stockItem.quantity <= 0 || !(linha.stockItem.price >= 0.0) {
        return false;
      };
    };
    let total: Float = this.BwmsSubtotalDoCarrinho(null, 0);
    if !(total < 2147483648.0) || !this.BwmsDebitar(Cast<Int32>(total)) {
      return false;
    };
    for linha in itens {
      let estoque: ref<VirtualStockItem> = linha.stockItem;
      while linha.purchaseAmount > 0 {
        let entrega: Int32 = this.BwmsEntregar(estoque.itemID, estoque, estoque.quantity);
        if entrega != 1 {
          // Uma entrega incerta fica fora do estorno automático. As demais unidades
          // permanecem no carrinho e contam pelo total inteiro do restante.
          let incerta: Int32 = entrega < 0 ? 1 : 0;
          this.BwmsEstornar(Cast<Int32>(this.BwmsSubtotalDoCarrinho(linha, linha.purchaseAmount - incerta)));
          return false;
        };
        linha.purchaseAmount -= 1;
      };
      this.cart.Remove(estoque);
    };
    return true;
  }

  public final func BwmsCompraDireta(item: ItemID, estoque: ref<VirtualStockItem>, quantidade: Int32, preco: Int32) -> Bool {
    if quantidade <= 0 || !this.BwmsIniciarCompra() {
      return false;
    };
    let comprou: Bool = false;
    if this.BwmsDebitar(preco) {
      let entrega: Int32 = this.BwmsEntregar(item, estoque, quantidade);
      if entrega == 0 {
        this.BwmsEstornar(preco);
      };
      comprou = entrega == 1;
    };
    this.RefreshCurrentBalances();
    this.bwmsCompraEmCurso = false;
    return comprou;
  }

  private final func BwmsIniciarCompra() -> Bool {
    if this.bwmsCompraEmCurso || !this.BwmsCartReady() || this.bwmsDonoCompraIncerta == this.player {
      return false;
    };
    this.bwmsCompraEmCurso = true;
    return true;
  }

  public final func BwmsValorDoCarrinho() -> Float {
    if !this.BwmsCartReady() {
      return -1.0;
    };
    return this.BwmsSubtotalDoCarrinho(null, 0);
  }

  private final func BwmsSubtotalDoCarrinho(linha: ref<VirtualCartItem>, quantidade: Int32) -> Float {
    let total: Float = 0.0;
    for item in this.cart.GetCart() {
      let lotes: Int32 = item == linha ? quantidade : item.purchaseAmount;
      total += item.stockItem.price * Cast<Float>(lotes);
    };
    return total;
  }

  private final func BwmsTotalComEstoque(estoque: ref<VirtualStockItem>, linha: ref<VirtualCartItem>, lotes: Int32) -> Float {
    let adicional: Float = IsDefined(linha) ? 0.0 : estoque.price * Cast<Float>(lotes);
    return this.BwmsSubtotalDoCarrinho(linha, lotes) + adicional;
  }

  private final func BwmsSaldo() -> Int32 {
    return this.transactionSystem.GetItemQuantity(this.player, MarketSystem.Money());
  }

  private final func BwmsDebitar(preco: Int32) -> Bool {
    let antes: Int32 = this.BwmsSaldo();
    if preco < 0 || antes < preco {
      return false;
    };
    if preco == 0 {
      return true;
    };
    let aceito: Bool = this.transactionSystem.RemoveItemByTDBID(this.player, t"Items.money", preco);
    let debito: Int32 = antes - this.BwmsSaldo();
    if aceito && debito == preco {
      return true;
    };
    if debito > 0 && debito <= preco {
      this.BwmsEstornar(debito);
    } else if aceito || debito != 0 {
      this.BwmsCompraIncerta("debit", preco, debito);
    };
    return false;
  }

  private final func BwmsEntregar(item: ItemID, estoque: ref<VirtualStockItem>, quantidade: Int32) -> Int32 {
    if IsDefined(estoque) {
      item = ItemID.FromTDBID(estoque.itemTDBID);
    };
    if !ItemID.IsValid(item) {
      return 0;
    };
    if IsDefined(estoque) {
      let dados: ref<gameItemData> = this.inventoryManager.CreateBasicItemData(item, this.player);
      if !IsDefined(dados) {
        return 0;
      };
      dados.isVirtualItem = true;
      AtelierItemsHelper.ScaleItem(this.player, dados, estoque.quality);
    };
    let consulta: ItemID = ItemID.CreateQuery(ItemID.GetTDBID(item));
    let antes: Int32 = this.transactionSystem.GetItemQuantityWithDuplicates(this.player, consulta);
    if this.transactionSystem.GiveItem(this.player, item, quantidade) {
      if IsDefined(estoque) {
        this.SaveOwnedItem(estoque);
      };
      return 1;
    };
    let delta: Int32 = this.transactionSystem.GetItemQuantityWithDuplicates(this.player, consulta) - antes;
    if delta != 0 {
      this.BwmsCompraIncerta("delivery", quantidade, delta);
      return -1;
    };
    return 0;
  }

  private final func BwmsEstornar(valor: Int32) -> Void {
    if valor <= 0 {
      return;
    };
    let antes: Int32 = this.BwmsSaldo();
    this.transactionSystem.GiveItem(this.player, MarketSystem.Money(), valor);
    let credito: Int32 = this.BwmsSaldo() - antes;
    if credito != valor {
      this.BwmsCompraIncerta("refund", valor, credito);
    };
  }

  private final func BwmsCompraIncerta(etapa: String, esperado: Int32, observado: Int32) -> Void {
    this.bwmsDonoCompraIncerta = this.player;
    LogError("BWMS Virtual Atelier: " + etapa + " requires verification (expected " + ToString(esperado) + ", observed " + ToString(observado) + ")");
  }
"#;

pub(super) fn ajustar_carrinho(texto: &str) -> Option<String> {
    if texto.matches(COMPRA_ORIGINAL).count() != 1 || texto.matches(LIMITE).count() != 1 {
        return None;
    }
    let mut texto = texto.replacen(LIMITE, &format!("{LIMITE}{CAMPOS}"), 1).replacen(COMPRA_ORIGINAL, COMPRA, 1);
    if texto.matches(QUANTIDADE_ORIGINAL).count() == 1 {
        texto = texto.replacen(QUANTIDADE_ORIGINAL, QUANTIDADE, 1);
    }
    if texto.matches(ACESSIVEL_ORIGINAL).count() == 1 {
        texto = texto.replacen(ACESSIVEL_ORIGINAL, ACESSIVEL, 1);
    }
    Some(texto)
}

const CONFIRMAR: &str = r#"      this.cartManager.PurchaseGoods(this.cartManager.GetCurrentGoods());
      if this.cartManager.GetCartSize() != 0 {
        this.popupToken = null;
        this.RefreshCartControls();
        this.RefreshMoneyLabels();
        return;
      };
      this.allItemsAdded = false;
      this.RefreshCartControls();
      this.RefreshMoneyLabels();
      this.RefreshVirtualItemState();
      this.PlaySound(n"Item", n"OnBuy");
"#;

const CONFIRMAR_COM_RESULTADO: &str = r#"      let comprou: Bool = this.cartManager.BwmsCompraDoCarrinho();
      this.allItemsAdded = this.AreCurrentPageGoodsAdded();
      this.RefreshCartControls();
      this.RefreshMoneyLabels();
      this.RefreshVirtualItemState();
      if comprou {
        this.PlaySound(n"Item", n"OnBuy");
      };
"#;

const DIRETA_ORIGINAL: &str = r#"  private func BuyItemFromVirtualVendor(inventoryItemData: InventoryItemData) {
    let itemID: ItemID = InventoryItemData.GetID(inventoryItemData);
    let price = InventoryItemData.GetPrice(inventoryItemData);
    let quantity: Int32 = InventoryItemData.GetQuantity(inventoryItemData);
    let stockItem: ref<VirtualStockItem> = this.GetStockItemFromItemData(inventoryItemData);
    let itemData: ref<gameItemData>;
    let transactionSystem: ref<TransactionSystem> = GameInstance.GetTransactionSystem(this.player.GetGame());
    let inventoryManager: ref<InventoryManager> = GameInstance.GetInventoryManager(this.player.GetGame());
    let playerMoney: Int32 = this.vendorDataManager.GetLocalPlayerCurrencyAmount();
    let vendorNotification: ref<UIMenuNotificationEvent>;

    if playerMoney < Cast<Int32>(price) {
      vendorNotification = new UIMenuNotificationEvent();
      vendorNotification.m_notificationType = UIMenuNotificationType.VNotEnoughMoney;
      GameInstance.GetUISystem(this.player.GetGame()).QueueEvent(vendorNotification);
    } else {
      if IsDefined(stockItem) {
        itemID = ItemID.FromTDBID(stockItem.itemTDBID);
        itemData = inventoryManager.CreateBasicItemData(itemID, this.player);
        itemData.isVirtualItem = true;
        AtelierItemsHelper.ScaleItem(this.player, itemData, stockItem.quality);
      };
      transactionSystem.GiveItem(this.player, itemID, quantity);
      transactionSystem.RemoveItemByTDBID(this.player, t"Items.money", Cast(price));
      if IsDefined(stockItem) {
        this.cartManager.SaveOwnedItem(stockItem);
      };
      this.cartManager.SyncCurrentBalances();
      this.RefreshMoneyLabels();
      this.RefreshVirtualItemState();
      this.PlaySound(n"Item", n"OnBuy");
    };
  }
"#;

const DIRETA: &str = r#"  private func BuyItemFromVirtualVendor(inventoryItemData: InventoryItemData) {
    if !IsDefined(this.cartManager) {
      return;
    };
    let valor: Float = InventoryItemData.GetPrice(inventoryItemData);
    if !(valor >= 0.0 && valor < 2147483648.0) {
      return;
    };
    let preco: Int32 = Cast<Int32>(valor);
    if this.cartManager.GetCurrentPlayerMoney() < preco {
      this.ShowNotEnoughMoneyNotification();
      return;
    };
    let item: ItemID = InventoryItemData.GetID(inventoryItemData);
    let quantidade: Int32 = InventoryItemData.GetQuantity(inventoryItemData);
    let estoque: ref<VirtualStockItem> = this.GetStockItemFromItemData(inventoryItemData);
    let comprou: Bool = this.cartManager.BwmsCompraDireta(item, estoque, quantidade, preco);
    this.RefreshMoneyLabels();
    this.RefreshVirtualItemState();
    if comprou {
      this.PlaySound(n"Item", n"OnBuy");
    };
  }
"#;

const SALDO_CONTROLES: &str = "    let playerMoney: Int32 = this.cartManager.GetCurrentPlayerMoney();\n    let cartSize: Int32 = this.cartManager.GetCartSize();";
const BOTAO_PAGINA: &str = r#"    let enoughMoneyForBuyAll: Bool = playerMoney >= this.cartManager.GetCurrentGoodsPrice() + this.GetCurrentPageGoodsPriceToAdd();
    let addAllButtonEnabled: Bool = ArraySize(this.pendingPageStock) > 0 && enoughMoneyForBuyAll && !this.AreCurrentPageGoodsAdded();"#;
const PRECO_PAGINA: &str = r#"  private final func GetCurrentPageGoodsPriceToAdd() -> Int32 {
    let total: Float = 0.0;
    for stockItem in this.pendingPageStock {
      if !this.cartManager.IsStockAddedToCart(stockItem) {
        total += stockItem.price;
      };
    };
    return Cast<Int32>(total);
  }
"#;
const PODE_ADICIONAR_PAGINA: &str = r#"  private final func BwmsPodeAdicionarPagina() -> Bool {
    let total: Float = this.cartManager.BwmsValorDoCarrinho();
    if !(total >= 0.0) {
      return false;
    };
    let novos: Bool = false;
    for stockItem in this.pendingPageStock {
      if !this.cartManager.IsStockAddedToCart(stockItem) {
        if !IsDefined(stockItem) || stockItem.quantity <= 0 || !(stockItem.price >= 0.0) {
          return false;
        };
        novos = true;
        total += stockItem.price;
      };
    };
    return novos && total < 2147483648.0 && Cast<Int32>(total) <= this.cartManager.GetCurrentPlayerMoney();
  }
"#;
const ADICIONAR_PAGINA: &str = r#"  protected cb func OnAddAllConfirmationPopupClosed(data: ref<inkGameNotificationData>) {
    let resultData: ref<GenericMessageNotificationCloseData> = data as GenericMessageNotificationCloseData;
    if Equals(resultData.result, GenericMessageNotificationResult.Confirm) {
      for stockItem in this.pendingPageStock {
        if !this.cartManager.IsStockAddedToCart(stockItem) {
          this.cartManager.AddToCart(stockItem, 1);
        };
      };
      this.allItemsAdded = true;
      this.RefreshCartControls();
      this.RefreshMoneyLabels();
      this.RefreshVirtualItemState();
      this.PlaySound(n"Item", n"OnDisassemble");
    };

    this.popupToken = null;
  }
"#;
const ADICIONAR_PAGINA_VALIDADA: &str = r#"  protected cb func OnAddAllConfirmationPopupClosed(data: ref<inkGameNotificationData>) {
    let resultData: ref<GenericMessageNotificationCloseData> = data as GenericMessageNotificationCloseData;
    if IsDefined(resultData) && IsDefined(this.cartManager) && Equals(resultData.result, GenericMessageNotificationResult.Confirm) {
      let mudou: Bool = false;
      if this.BwmsPodeAdicionarPagina() {
        for stockItem in this.pendingPageStock {
          if !this.cartManager.IsStockAddedToCart(stockItem) && this.cartManager.AddToCart(stockItem, 1) {
            mudou = true;
          };
        };
      };
      this.allItemsAdded = this.AreCurrentPageGoodsAdded();
      this.RefreshCartControls();
      this.RefreshMoneyLabels();
      this.RefreshVirtualItemState();
      if mudou {
        this.PlaySound(n"Item", n"OnDisassemble");
      };
    };

    this.popupToken = null;
  }
"#;

const ABRIR_LOJA: &str = r#"    this.PopulateVirtualShop();
    this.RefreshCartControls();
    this.RefreshMoneyLabels();

    this.SetTimeDilatation(true);"#;
const CLASSE_LOJA: &str = "public class VirtualStoreController extends gameuiMenuGameController {\n";
const ATUALIZAR_SALDOS: &str = r#"  private final func BwmsAtualizarSaldos() -> Void {
    this.RefreshMoneyLabels();
    let bb: ref<IBlackboard> = this.GetBlackboardSystem().Get(GetAllBlackboardDefs().UI_Vendor);
    if IsDefined(bb) {
      bb.SignalVariant(GetAllBlackboardDefs().UI_Vendor.VendorData);
    };
  }

"#;
const SALDO_INTEIRO: &str = r#"
// A animação de créditos do jogo arredonda valores inteiros grandes para Float.
@wrapMethod(VendorHubMenuGameController)
private final func UpdateMoney() -> Void {
  if IsDefined(this.m_vendorUserData) && IsDefined(this.m_vendorUserData.vendorData)
      && Equals(this.m_vendorUserData.vendorData.data.vendorId, "VirtualVendor")
      && IsDefined(this.m_player) && inkWidgetRef.IsValid(this.m_playerCreditsValue) {
    let saldo: Int32 = VendorDataManager.GetLocalPlayerCurrencyAmount(this.m_player);
    if saldo > 16777216 {
      inkTextRef.SetText(this.m_playerCreditsValue, IntToString(saldo));
      return;
    };
  };
  wrappedMethod();
}
"#;

pub(super) fn ajustar_loja(texto: &mut String) {
    let carrinho = texto.matches(CONFIRMAR).count() == 1;
    let direta = texto.matches(DIRETA_ORIGINAL).count() == 1;
    // Só a loja reconhecida inteira recebe a integração com o cabeçalho do jogo.
    let saldos = carrinho && direta && texto.matches(CLASSE_LOJA).count() == 1
        && texto.matches(ABRIR_LOJA).count() == 1
        && !texto.contains("BwmsAtualizarSaldos") && !texto.contains("@wrapMethod(VendorHubMenuGameController)");
    let atualizar = |trecho: &str| {
        if saldos {
            trecho.replacen("this.RefreshMoneyLabels();", "this.BwmsAtualizarSaldos();", 1)
        } else {
            trecho.to_owned()
        }
    };
    if saldos {
        *texto = texto.replacen(CLASSE_LOJA, &format!("{CLASSE_LOJA}{ATUALIZAR_SALDOS}"), 1);
        // O primeiro valor do contador é zero até o menu processar a notificação de abertura.
        *texto = texto.replacen(ABRIR_LOJA, &atualizar(ABRIR_LOJA), 1);
        texto.push_str(SALDO_INTEIRO);
    }
    if carrinho {
        *texto = texto.replacen(CONFIRMAR, &atualizar(CONFIRMAR_COM_RESULTADO), 1);
    }
    if direta {
        *texto = texto.replacen(DIRETA_ORIGINAL, &atualizar(DIRETA), 1);
    }
    if texto.matches("GetCurrentPageGoodsPriceToAdd(").count() == 2
        && [SALDO_CONTROLES, BOTAO_PAGINA, PRECO_PAGINA, ADICIONAR_PAGINA].iter().all(|origem| texto.matches(*origem).count() == 1)
    {
        *texto = texto.replacen(SALDO_CONTROLES, "    let cartSize: Int32 = this.cartManager.GetCartSize();", 1)
            .replacen(BOTAO_PAGINA, "    let addAllButtonEnabled: Bool = this.BwmsPodeAdicionarPagina();", 1)
            .replacen(PRECO_PAGINA, PODE_ADICIONAR_PAGINA, 1)
            .replacen(ADICIONAR_PAGINA, ADICIONAR_PAGINA_VALIDADA, 1);
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[cfg(feature = "devtools")]
    #[test]
    fn captura_da_loja_exige_inicio_unico_e_nao_duplica_o_evento() {
        let inicio = "  public cb func OnInitialize() -> Bool {\n    this.isUninitializing = false;\n    this.InitializeCoreSystems();\n";
        let fonte = format!("public class VirtualStoreController extends gameuiMenuGameController {{\n{inicio}    this.InitializeWidgets();\n    this.cartManager.BwmsCompraDoCarrinho();\n    this.cartManager.BwmsCompraDireta(item);\n  }}\n}}");
        for outra in [fonte.replace(inicio, ""), fonte.replace(inicio, &inicio.repeat(2)),
                      fonte.replace("BwmsCompraDireta", "OutraCompra")] {
            let mut texto = outra.clone();
            adicionar_teste_de_compra(&mut texto);
            assert_eq!(texto, outra);
        }
        let mut loja = fonte;
        adicionar_teste_de_compra(&mut loja);
        let primeira = loja.clone();
        adicionar_teste_de_compra(&mut loja);
        assert_eq!(loja, primeira);
        let (_, depois) = loja.split_once(inicio).unwrap();
        let (captura, _) = depois.split_once("this.InitializeWidgets();").unwrap();
        assert_eq!(captura.matches(".lojaDaCompra = this;").count(), 1);
        assert_eq!(loja.matches("cb func OnBwmsAtelierCompraTeste(").count(), 1);
        assert!(loja.contains("this.GetRootWidget() != estado.tela"));
    }

    #[test]
    fn saldo_da_loja_virtual_avisa_o_cabecalho_na_abertura_e_nas_duas_compras() {
        let classe = "public class VirtualStoreController extends gameuiMenuGameController {\n";
        let mut loja = format!("module VirtualAtelier.UI\n{classe}{ABRIR_LOJA}{CONFIRMAR}{DIRETA_ORIGINAL}}}\n");
        ajustar_loja(&mut loja);
        assert_eq!(loja.matches("this.BwmsAtualizarSaldos();").count(), 3);
        assert!(loja.contains("this.PopulateVirtualShop();\n    this.RefreshCartControls();\n    this.BwmsAtualizarSaldos();"));
        assert_eq!(loja.matches("bb.SignalVariant(GetAllBlackboardDefs().UI_Vendor.VendorData);").count(), 1);
        assert_eq!(loja.matches("@wrapMethod(VendorHubMenuGameController)").count(), 1);
        let (_, metodo) = loja.split_once("@wrapMethod(VendorHubMenuGameController)").unwrap();
        assert!(metodo.contains("Equals(this.m_vendorUserData.vendorData.data.vendorId, \"VirtualVendor\")"));
        assert!(metodo.contains("saldo > 16777216"));
        assert!(metodo.contains("inkTextRef.SetText(this.m_playerCreditsValue, IntToString(saldo));"));
        assert_eq!(metodo.matches("wrappedMethod();").count(), 1);
        let uma_vez = loja.clone();
        ajustar_loja(&mut loja);
        assert_eq!(loja, uma_vez);
    }

    #[test]
    fn saldo_do_vendedor_nao_muda_com_fonte_incompleta_ou_ambigua() {
        let classe = "public class VirtualStoreController extends gameuiMenuGameController {\n";
        let fonte = format!("{classe}{ABRIR_LOJA}{CONFIRMAR}{DIRETA_ORIGINAL}}}\n");
        for mut texto in [
            fonte.replace(classe, ""),
            fonte.replace(classe, &classe.repeat(2)),
            fonte.replace(ABRIR_LOJA, ""),
            fonte.replace(ABRIR_LOJA, &ABRIR_LOJA.repeat(2)),
            fonte.replace(DIRETA_ORIGINAL, ""),
            fonte.replace(CONFIRMAR, ""),
            fonte.replace(DIRETA_ORIGINAL, &DIRETA_ORIGINAL.repeat(2)),
            fonte.replace(CONFIRMAR, &CONFIRMAR.repeat(2)),
            format!("{fonte}\n@wrapMethod(VendorHubMenuGameController)\n"),
            format!("{fonte}\n// BwmsAtualizarSaldos\n"),
        ] {
            ajustar_loja(&mut texto);
            assert!(!texto.contains("this.BwmsAtualizarSaldos();"));
            assert!(!texto.contains("SignalVariant("));
            assert!(!texto.contains("inkTextRef.SetText(this.m_playerCreditsValue"));
        }
    }

    #[test]
    fn botao_e_confirmacao_da_pagina_usam_o_total_do_checkout() {
        let fonte = format!("{SALDO_CONTROLES}\n{BOTAO_PAGINA}\n{PRECO_PAGINA}{ADICIONAR_PAGINA}");
        let mut loja = fonte.clone();
        ajustar_loja(&mut loja);
        assert_eq!(loja.matches("this.BwmsPodeAdicionarPagina()").count(), 2);
        assert!(loja.contains("let total: Float = this.cartManager.BwmsValorDoCarrinho();"));
        assert_eq!(loja.matches("Cast<Int32>(total)").count(), 1);
        assert!(!loja.contains("GetCurrentPageGoodsPriceToAdd"));
        let confirmacao = loja.split_once("protected cb func OnAddAllConfirmationPopupClosed").unwrap().1;
        assert!(confirmacao.find("if this.BwmsPodeAdicionarPagina()").unwrap() < confirmacao.find("this.cartManager.AddToCart(").unwrap());
        assert!(confirmacao.contains("if mudou {\n        this.PlaySound("));

        let mut personalizado = fonte.replace("this.allItemsAdded = true;", "this.AoAdicionarPagina();");
        let anterior = personalizado.clone();
        ajustar_loja(&mut personalizado);
        assert_eq!(personalizado, anterior);

        let outra_chamada = format!("{fonte}\nthis.GetCurrentPageGoodsPriceToAdd();");
        let mut loja = outra_chamada.clone();
        ajustar_loja(&mut loja);
        assert_eq!(loja, outra_chamada);
    }
}

#[cfg(feature = "devtools")]
pub(super) fn adicionar_teste_de_compra(texto: &mut String) {
    const INICIO: &str = "  public cb func OnInitialize() -> Bool {\n    this.isUninitializing = false;\n    this.InitializeCoreSystems();\n";
    const CAPTURA: &str = r#"    let bwmsDono: ref<PlayerPuppet> = this.player as PlayerPuppet;
    if IsDefined(bwmsDono) && IsDefined(bwmsDono.m_bwmsTelaMod) {
      bwmsDono.m_bwmsTelaMod.lojaDaCompra = this;
    };
"#;
    if texto.matches(CLASSE_LOJA).count() == 1
        && texto.matches(INICIO).count() == 1
        && !texto.contains("OnBwmsAtelierCompraTeste")
        && texto.contains("this.cartManager.BwmsCompraDoCarrinho()")
        && texto.contains("this.cartManager.BwmsCompraDireta(")
    {
        *texto = texto.replacen(INICIO, &format!("{INICIO}{CAPTURA}"), 1)
            .replacen(CLASSE_LOJA, &format!("{CLASSE_LOJA}{TESTE_DE_COMPRA}"), 1);
    }
}

#[cfg(feature = "devtools")]
const TESTE_DE_COMPRA: &str = r#"
  protected cb func OnBwmsAtelierCompraTeste(evt: ref<BwmsAtelierCompraTeste>) -> Bool {
    let jogador: ref<PlayerPuppet> = this.player as PlayerPuppet;
    if !IsDefined(jogador) || !IsDefined(evt) || evt.resultado != 0 {
      return false;
    };
    let estado: ref<BwmsTelaModEstado> = jogador.m_bwmsTelaMod;
    if !IsDefined(estado) || estado.compraAtelier != evt {
      return false;
    };
    if this.isUninitializing || estado.lojaDaCompra != this || !IsDefined(estado.tela) || this.GetRootWidget() != estado.tela {
      evt.resultado = -1;
      return false;
    };
    evt.resultado = this.BwmsTelaVaComprar() ? 1 : -1;
    return true;
  }

  private func BwmsTelaVaComprar() -> Bool {
      if !IsDefined(this.player) || !IsDefined(this.cartManager) || this.cartManager.GetCartSize() != 0 {
          BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA requer jogador e carrinho vazio", false);
          return false;
      };
      for estoque in this.virtualStock {
          if IsDefined(estoque) && estoque.itemTDBID == t"Items.CommonMaterial1"
              && Equals(estoque.sourceStoreID, n"bwms_telasmod_loja") && estoque.quantity == 3 && estoque.price == 100.0 {
              if this.cartManager.GetCurrentPlayerMoney() < 200 {
                  BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA saldo abaixo de 200 eddies", false);
                  return false;
              };
              return this.BwmsTelaVaComprarLote(estoque, false) && this.BwmsTelaVaComprarLote(estoque, true);
          };
      };
      BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA lote da loja de teste não encontrado", false);
      return false;
  }

  private func BwmsTelaVaComprarLote(estoque: ref<VirtualStockItem>, instantanea: Bool) -> Bool {
      let dono: ref<GameObject> = this.player;
      let ts: ref<TransactionSystem> = GameInstance.GetTransactionSystem(dono.GetGame());
      if !IsDefined(ts) {
          BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA TransactionSystem indisponível", false);
          return false;
      };
      let consulta: ItemID = ItemID.CreateQuery(estoque.itemTDBID);
      let dinheiro: ItemID = MarketSystem.Money();
      let saldo: Int32 = ts.GetItemQuantity(dono, dinheiro);
      let antes: Int32 = ts.GetItemQuantityWithDuplicates(dono, consulta);
      if instantanea {
          let entrada: ref<VendorInventoryItemData> = this.MaterializeStockItem(estoque, dono);
          if !IsDefined(entrada) {
              BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA oferta instantânea indisponível", false);
              return false;
          };
          this.BuyItemFromVirtualVendor(entrada.ItemData);
      } else {
          if !this.cartManager.AddToCart(estoque, 1) || this.cartManager.GetCurrentGoodsPrice() != 100 {
              BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA carrinho recusou o lote de 100 eddies", false);
              return false;
          };
          let confirmacao: ref<GenericMessageNotificationCloseData> = new GenericMessageNotificationCloseData();
          confirmacao.result = GenericMessageNotificationResult.Confirm;
          this.OnPurchaseConfirmationPopupClosed(confirmacao);
      };
      let debito: Int32 = saldo - ts.GetItemQuantity(dono, dinheiro);
      let entregues: Int32 = ts.GetItemQuantityWithDuplicates(dono, consulta) - antes;
      let carrinho: Int32 = this.cartManager.GetCartSize();
      let ok: Bool = debito == 100 && entregues == 3 && carrinho == 0;
      let rota: String = instantanea ? "instantânea" : "carrinho";
      BwmsTelaModLinha("[telasmod] VEREDITO-VA-COMPRA " + rota + ", débito " + ToString(debito)
          + ", itens entregues " + ToString(entregues) + ", carrinho " + ToString(carrinho) + ", compra-ok=" + ToString(ok), ok);
      return ok;
  }

"#;
