native func BwmsLongStr(fonte: String, arg: String, i: Int32) -> String;

public func BwmsLongStrJoin(fonte: String, arg: String) -> String {
  let saida: String = "";
  let i: Int32 = 0;
  let acabou: Bool = false;
  while i < 32 && !acabou {
    let p: String = BwmsLongStr(fonte, arg, i);
    if Equals(p, "") {
      acabou = true;
    } else {
      saida += p;
      i += 1;
    };
  };
  return saida;
}

public func BwmsDepotClasseLonga(path: String) -> String {
  return BwmsLongStrJoin("sectorclass", path);
}
