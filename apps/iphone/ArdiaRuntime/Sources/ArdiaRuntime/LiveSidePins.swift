import ArdiaCoreKit
import ArdiaShell
import Foundation
import Observation

@Observable
public final class LiveSidePins: SidePinStore {
  @ObservationIgnored private let sync: SyncCoordinator
  @ObservationIgnored private let phone: PhonePins
  @ObservationIgnored private let keeper: SpaceKeeper

  init(sync: SyncCoordinator, keeper: SpaceKeeper, phone: PhonePins = PhonePins()) {
    self.sync = sync
    self.keeper = keeper
    self.phone = phone
  }

  public func pins(in space: String?) -> SidePins {
    let member = member(space)
    let own = profile(member.id)
    let person = own ?? sibling(of: member)
    let synced = SidePins(
      favorites: person.map { Self.pins(from: $0.pinned).favorites } ?? [], pinned: own.map { Self.pins(from: $0.pinned).pinned } ?? [])
    let homes = Set(keeper.lineup.members.filter { $0.profileID == member.profileID }.map(\.id)).union([member.id])
    return synced.adding(phone.pins(favorites: homes, pinned: member.id))
  }

  public func pin(url: String, title: String, at spot: PinSpot, in space: String?) async -> String? {
    let member = member(space)
    guard let profile = (profile(member.id) ?? (spot == .favorites ? sibling(of: member) : nil))?.syncId else {
      return await phone.pin(url: url, title: title, at: spot, in: member.id)
    }
    return await sync.changePins { try await $0.pinTab(url: url, title: title, place: Self.place(spot), profileSyncId: profile) }
  }

  public func move(_ key: String, to spot: PinSpot, in space: String?) async -> Bool {
    let member = member(space)
    guard !PhonePins.holds(key) else { return await phone.move(key, to: spot, in: member.id) }
    if let profile = profile(member.id)?.syncId {
      return await sync.changePins { try await $0.movePin(key: key, place: Self.place(spot), profileSyncId: profile) } != nil
    }
    guard spot == .pinned, let pin = sibling(of: member).flatMap({ Self.pins(from: $0.pinned).favorites.first { $0.key == key } }), let link = pin.link,
      let kept = await phone.pin(url: link.url, title: link.title, at: .pinned, in: member.id)
    else { return false }
    if await unpin(key, in: member.id) { return true }
    _ = await phone.unpin(kept, in: member.id)
    return false
  }

  public func unpin(_ key: String, in space: String?) async -> Bool {
    let member = member(space)
    guard !PhonePins.holds(key) else { return await phone.unpin(key, in: member.id) }
    guard let profile = (profile(member.id) ?? sibling(of: member))?.syncId else { return false }
    return await sync.changePins { try await $0.unpin(key: key, profileSyncId: profile) } != nil
  }

  func pinnedLinks(in member: SpaceMember) -> [SideLink] {
    var seen: Set<String> = []
    return pins(in: member.id).pinned.flatMap(\.links).filter { seen.insert($0.url).inserted }
  }

  private func member(_ space: String?) -> SpaceMember { keeper.lineup.holding(space) }

  private var synced: [ViewProfile] {
    guard sync.isEnabled else { return [] }
    return (sync.view?.profiles ?? []).filter { !SpaceBook.isPhoneMember($0.syncId) }
  }

  private func profile(_ space: String) -> ViewProfile? { synced.first { $0.syncId == space } }

  private func sibling(of member: SpaceMember) -> ViewProfile? { synced.first { $0.loginsOwner == member.profileID } }

  nonisolated private static func place(_ spot: PinSpot) -> PinPlace {
    switch spot {
    case .favorites: .favorites
    case .pinned: .pinned
    }
  }

  nonisolated static func pins(from pinned: ViewPinned) -> SidePins {
    SidePins(
      favorites: pinned.tiles.map { tile in
        guard let folder = tile.folder, !folder.isEmpty else { return SidePin(link: link(tile.tab)) }
        return SidePin(key: tile.tab.key, title: tile.tab.title, kind: .folder(folder.map(link)))
      },
      pinned: pinned.sections.compactMap(section)
    )
  }

  nonisolated private static func section(_ section: ViewPinnedSection) -> SidePin? {
    switch section {
    case .tab(let tab): return SidePin(link: link(tab))
    case .group(let group):
      let links = links(in: section, depth: 0)
      guard !links.isEmpty else { return nil }
      let icon = LiveDeckSource.parsedIcon(group.icon)
      return SidePin(key: group.key, title: group.name, symbol: icon.symbol, emoji: icon.emoji, kind: .folder(links))
    }
  }

  nonisolated private static func links(in section: ViewPinnedSection, depth: Int) -> [SideLink] {
    switch section {
    case .tab(let tab): [link(tab)]
    case .group(let group): depth < 16 ? group.items.flatMap { links(in: $0, depth: depth + 1) } : []
    }
  }

  nonisolated private static func link(_ tab: ViewPinnedTab) -> SideLink {
    SideLink(key: tab.key, title: tab.title.isEmpty ? LiveDeckSource.host(of: tab.url) : tab.title, url: tab.url)
  }
}
