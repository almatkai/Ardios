import Foundation
import Observation

@Observable
public final class TabNames {
  public static let longest = 80
  static let key = "ArdiaTabNames"

  private var kept: [String: String]
  private var privates: [String: String] = [:]
  @ObservationIgnored private let defaults: UserDefaults

  public init(defaults: UserDefaults = .standard) {
    self.defaults = defaults
    kept = defaults.dictionary(forKey: Self.key) as? [String: String] ?? [:]
  }

  public func name(of id: String) -> String? { kept[id] ?? privates[id] }

  public func rename(_ tab: CoreTab, to name: String) {
    let tidy = String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(Self.longest))
    let own = tidy.isEmpty || tidy == tab.title ? nil : tidy
    if tab.isPrivate {
      privates[tab.id] = own
      return
    }
    guard kept[tab.id] != own else { return }
    kept[tab.id] = own
    save()
  }

  public func keep(only ids: Set<String>) {
    let open = kept.filter { ids.contains($0.key) }
    guard open.count != kept.count else { return }
    kept = open
    save()
  }

  public func forgetPrivate() {
    if !privates.isEmpty { privates = [:] }
  }

  public func forgetAll() {
    privates = [:]
    kept = [:]
    save()
  }

  private func save() {
    if kept.isEmpty {
      defaults.removeObject(forKey: Self.key)
    } else {
      defaults.set(kept, forKey: Self.key)
    }
  }
}
