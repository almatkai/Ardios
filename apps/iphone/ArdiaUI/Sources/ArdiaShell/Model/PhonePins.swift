import Foundation
import Observation

@Observable
public final class PhonePins: SidePinStore {
  nonisolated struct Saved: Codable, Hashable, Sendable {
    var key: String
    var space: String
    var spot: PinSpot
    var title: String
    var url: String
  }

  static let storageKey = "ArdiaPhonePins"
  static let prefix = "phone-"

  private var saved: [Saved]
  @ObservationIgnored private let defaults: UserDefaults
  @ObservationIgnored private let makeID: () -> String

  public init(defaults: UserDefaults = .standard, makeID: @escaping () -> String = { UUID().uuidString.lowercased() }) {
    self.defaults = defaults
    self.makeID = makeID
    saved = defaults.data(forKey: Self.storageKey).flatMap { try? JSONDecoder().decode([Saved].self, from: $0) } ?? []
  }

  private static func home(_ space: String?) -> String {
    space.flatMap { $0.isEmpty ? nil : $0 } ?? SpaceBook.homeSpace
  }

  public static func holds(_ key: String) -> Bool { key.hasPrefix(prefix) }

  public func pins(in space: String?) -> SidePins {
    let wanted = Self.home(space)
    return pins(favorites: [wanted], pinned: wanted)
  }

  public func pins(favorites: Set<String>, pinned: String) -> SidePins {
    func at(_ spot: PinSpot) -> [SidePin] {
      saved.filter { $0.spot == spot && (spot == .favorites ? favorites.contains(Self.home($0.space)) : Self.home($0.space) == pinned) }.map { SidePin(link: SideLink(key: $0.key, title: $0.title, url: $0.url)) }
    }
    return SidePins(favorites: at(.favorites), pinned: at(.pinned))
  }

  public func pin(url: String, title: String, at spot: PinSpot, in space: String?) async -> String? {
    if let known = saved.first(where: { Self.home($0.space) == Self.home(space) && $0.url == url }) {
      _ = await move(known.key, to: spot, in: space)
      return known.key
    }
    let key = Self.prefix + makeID()
    put(saved + [Saved(key: key, space: Self.home(space), spot: spot, title: title, url: url)])
    return key
  }

  public func move(_ key: String, to spot: PinSpot, in space: String?) async -> Bool {
    guard var pin = saved.first(where: { $0.key == key }) else { return false }
    guard pin.spot != spot else { return true }
    pin.spot = spot
    if spot == .pinned { pin.space = Self.home(space) }
    put(saved.filter { $0.key != key } + [pin])
    return true
  }

  public func unpin(_ key: String, in space: String?) async -> Bool {
    guard saved.contains(where: { $0.key == key }) else { return false }
    put(saved.filter { $0.key != key })
    return true
  }

  public func follow(_ links: [SideLink], in space: String) {
    var own = saved.filter { $0.spot == .pinned && Self.home($0.space) == space }
    let next = links.map { link in
      if let at = own.firstIndex(where: { $0.url == link.url }) { return own.remove(at: at) }
      return Saved(key: Self.prefix + makeID(), space: space, spot: .pinned, title: link.title, url: link.url)
    }
    put(saved.filter { !($0.spot == .pinned && Self.home($0.space) == space) } + next)
  }

  public func join(_ spaces: [String: String]) {
    guard !spaces.isEmpty else { return }
    put(saved.map { pin in
      var pin = pin
      pin.space = spaces[Self.home(pin.space)] ?? pin.space
      return pin
    })
  }

  public func drop(_ gone: Set<String>) {
    put(saved.filter { !gone.contains(Self.home($0.space)) })
  }

  private func put(_ next: [Saved]) {
    guard next != saved else { return }
    saved = next
    if let data = try? JSONEncoder().encode(next) { defaults.set(data, forKey: Self.storageKey) }
  }
}
