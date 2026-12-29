import ArdiaDesign
import Observation
import SwiftUI

nonisolated public enum PinSpot: String, Hashable, Sendable, Codable {
  case favorites
  case pinned
}

nonisolated public struct SideLink: Hashable, Sendable, Identifiable {
  public var key: String
  public var title: String
  public var url: String

  public init(key: String, title: String, url: String) {
    self.key = key
    self.title = title
    self.url = url
  }

  public var id: String { key }
  public var pinnedLink: PinnedLink { PinnedLink(key: key, url: url) }
}

nonisolated public struct SidePin: Hashable, Sendable, Identifiable {
  public enum Kind: Hashable, Sendable {
    case link(SideLink)
    case folder([SideLink])
  }

  public var key: String
  public var title: String
  public var symbol: String?
  public var emoji: String?
  public var kind: Kind

  public init(key: String, title: String, symbol: String? = nil, emoji: String? = nil, kind: Kind) {
    self.key = key
    self.title = title
    self.symbol = symbol
    self.emoji = emoji
    self.kind = kind
  }

  public init(link: SideLink) {
    self.init(key: link.key, title: link.title, kind: .link(link))
  }

  public var id: String { key }

  public var links: [SideLink] {
    switch kind {
    case .link(let link): [link]
    case .folder(let links): links
    }
  }

  public var link: SideLink? {
    if case .link(let link) = kind { return link }
    return nil
  }
}

nonisolated public struct SidePins: Hashable, Sendable {
  public var favorites: [SidePin]
  public var pinned: [SidePin]

  public init(favorites: [SidePin] = [], pinned: [SidePin] = []) {
    self.favorites = favorites
    self.pinned = pinned
  }

  public static let none = SidePins()

  public func adding(_ other: SidePins) -> SidePins {
    SidePins(favorites: favorites + other.favorites, pinned: pinned + other.pinned)
  }

  public var links: [SideLink] { (favorites + pinned).flatMap(\.links) }
}

@MainActor
public protocol SidePinStore: AnyObject, Observable {
  func pins(in space: String?) -> SidePins
  func pin(url: String, title: String, at spot: PinSpot, in space: String?) async -> String?
  func move(_ key: String, to spot: PinSpot, in space: String?) async -> Bool
  func unpin(_ key: String, in space: String?) async -> Bool
}

nonisolated public enum BookmarkOutcome: Hashable, Sendable {
  case added
  case waiting
  case failed
}

@MainActor
public protocol SidebarActions: AnyObject, Observable {
  var canReopenTab: Bool { get }
  func closeTab(_ id: String) -> Bool
  func reopenTab(_ id: String, selecting selected: String?) -> Bool
  func reopenLastClosed()
}

nonisolated extension EnvironmentValues {
  @Entry public var sidePins: (any SidePinStore)?
  @Entry public var sidebarActions: (any SidebarActions)?
}
