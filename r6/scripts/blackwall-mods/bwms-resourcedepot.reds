native func BwmsResourceExists(path: String) -> Bool
native func BwmsResourceExistsByHash(path: Uint64) -> Bool
native func BwmsArchiveExists(name: String) -> Bool

native func BwmsDepotIsResourceLoaded(path: String) -> Bool
native func BwmsDepotLoadedResourceClass(path: String) -> String

native func BwmsDepotRemoveResourceFromCache(path: Uint64) -> Bool

native func BwmsDepotLoadResourceToken(path: Uint64) -> Uint64
native func BwmsDepotLoadCachedResourceToken(path: Uint64) -> Uint64

public static func BwmsDepotLoadResource(path: ResRef) -> ref<ResourceToken> {
    let hash: Uint64 = BwmsResRefToHash(path);
    let id: Uint64 = BwmsDepotLoadCachedResourceToken(hash);
    if id == 0ul {
        return null;
    }
    return ResourceToken.FromId(id);
}
