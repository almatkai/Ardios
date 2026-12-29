#if canImport(WebKit)
import CryptoKit
import Foundation
import WebKit

public enum WebProfiles {
  nonisolated static func identifier(of profile: String) -> UUID {
    let digest = Array(SHA256.hash(data: Data(profile.utf8)).prefix(16))
    return digest.withUnsafeBytes { UUID(uuid: $0.loadUnaligned(as: uuid_t.self)) }
  }

  public static func store(for profile: String?) -> WKWebsiteDataStore {
    profile.map { WKWebsiteDataStore(forIdentifier: identifier(of: $0)) } ?? .default()
  }

  public static func removeData(ofTypes types: Set<String>, modifiedSince since: Date) async {
    await WKWebsiteDataStore.default().removeData(ofTypes: types, modifiedSince: since)
    for id in await WKWebsiteDataStore.allDataStoreIdentifiers {
      await WKWebsiteDataStore(forIdentifier: id).removeData(ofTypes: types, modifiedSince: since)
    }
  }

  public static func erase(_ profile: String) async {
    let store = WKWebsiteDataStore(forIdentifier: identifier(of: profile))
    await store.removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast)
  }

  public static func prune(keeping profiles: Set<String>) async {
    let kept = Set(profiles.map(identifier))
    for id in await WKWebsiteDataStore.allDataStoreIdentifiers where !kept.contains(id) {
      try? await WKWebsiteDataStore.remove(forIdentifier: id)
    }
  }
}
#endif
