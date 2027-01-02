import ArdiaCoreKit
import ArdiaDesign
import ArdiaShell
import ArdiaWeb
import Foundation
import Observation

@Observable
public final class LiveProfiles: ProfileDirectory {
  public let keeper: SpaceKeeper
  @ObservationIgnored private let runtime: CoreRuntime
  @ObservationIgnored private weak var model: AppModel?
  @ObservationIgnored private let deck: LiveDeckSource
  @ObservationIgnored private let sync: SyncCoordinator
  @ObservationIgnored private let pins: LiveSidePins
  @ObservationIgnored private let phonePins: PhonePins
  @ObservationIgnored private let web: WebSession
  @ObservationIgnored var changed: () -> Void = {}
  @ObservationIgnored private var surfaceWatch: Task<Void, Never>?

  init(
    keeper: SpaceKeeper, runtime: CoreRuntime, model: AppModel, deck: LiveDeckSource, sync: SyncCoordinator, pins: LiveSidePins,
    phonePins: PhonePins, web: WebSession
  ) {
    self.keeper = keeper
    self.runtime = runtime
    self.model = model
    self.deck = deck
    self.sync = sync
    self.pins = pins
    self.phonePins = phonePins
    self.web = web
    web.profileOf = { [weak keeper] tab in keeper?.lineup.webProfile(of: tab.spaceId) }
    sync.fillView = { [weak keeper] view in keeper.map { Self.fill(view, with: $0.lineup) } ?? view }
    sync.wireProfile = { [weak keeper] id in keeper.map { Self.wireProfile(id, in: $0) } ?? id }
    sync.onSynced = { [weak self] view in self?.note(view) }
  }

  func start() {
    guard surfaceWatch == nil, let model else { return }
    let kept = keeper.keptWebProfiles
    Task { await WebProfiles.prune(keeping: kept) }
    surfaceWatch = Task { [weak self] in
      for await away in Observations({ model.shell.surface != .browsing && !model.isIncognito }) where away {
        self?.followComputer()
      }
    }
  }

  func settleWithoutSync() {
    if !sync.isEnabled { note(nil) }
  }

  public var profiles: [ProfileEntry] {
    keeper.lineup.profiles.map {
      ProfileEntry(id: $0.id, name: $0.name, look: LiveDeckSource.look(for: $0.color), canDelete: keeper.canDelete(profile: $0.id))
    }
  }

  public var currentProfileID: String? { deck.member?.profileID }

  public func selectProfile(id: String) {
    guard let here = deck.member, here.profileID != id, keeper.lineup.profiles.contains(where: { $0.id == id }) else { return }
    let target = keeper.member(for: here, profile: id)
    let landing = landing(from: here, to: target)
    if keeper.tells(target) { sync.showPerson(place: target.place, owner: target.profileID) }
    model?.personActed()
    show(target, landing: landing)
  }

  public func createProfile(name: String) {
    let used = Set(keeper.lineup.profiles.compactMap(\.color))
    let color = SpacePreset.allCases.map(\.rawValue).first { !used.contains($0) }
    selectProfile(id: keeper.createProfile(name: name, color: color))
  }

  public func deleteProfile(id: String) {
    guard keeper.canDelete(profile: id), let here = deck.member else { return }
    let lineup = keeper.lineup
    let going = lineup.members.filter { $0.profileID == id }
    let closing = going.flatMap { deck.tabs(in: $0) }.map(\.id)
    let leaving = here.profileID == id
    let wasShown = runtime.tabsSnapshot().selectedId.map(closing.contains) ?? false
    let next = leaving ? lineup.members.first { $0.place == here.place && $0.profileID != id } ?? lineup.members.first { $0.profileID != id } : here
    closing.forEach { apply(.close(id: $0)) }
    phonePins.drop(Set(going.map(\.id)))
    keeper.deleteProfile(id)
    let target = keeper.lineup.holding(next?.id)
    if leaving || wasShown { show(target, landing: Landing(tab: deck.tabs(in: target).max { $0.lastActiveMs < $1.lastActiveMs }?.id, replacesPage: wasShown)) } else { settle() }
    Task { await WebProfiles.erase(id) }
  }

  private struct Landing {
    var tab: String?
    var replacesPage: Bool
  }

  private func landing(from here: SpaceMember, to target: SpaceMember) -> Landing {
    let selected = runtime.tabsSnapshot().selectedId
    let replaces = deck.tabs(in: here).contains { $0.id == selected }
    let twins = swapTabs(from: here, to: target)
    let latest = deck.tabs(in: target).max { $0.lastActiveMs < $1.lastActiveMs }?.id
    return Landing(tab: selected.flatMap { twins[$0] } ?? latest, replacesPage: replaces)
  }

  private func show(_ member: SpaceMember, landing: Landing) {
    deck.enter(member)
    if landing.replacesPage, let model {
      if model.shell.surface == .browsing, !model.isIncognito {
        model.selectTab(id: landing.tab)
      } else if let tab = landing.tab {
        apply(.select(id: tab))
      }
    }
    settle()
  }

  private func settle() {
    model?.refreshTabs()
    model?.refreshSpaceScope()
    web.profilesChanged(in: runtime.tabsSnapshot())
    if sync.isEnabled { sync.republish() }
    changed()
  }

  private func swapTabs(from here: SpaceMember, to target: SpaceMember) -> [String: String] {
    guard here.id != target.id else { return [:] }
    let own = deck.tabs(in: target)
    guard keeper.book.rules.tabsFollow || (own.isEmpty && pins.pinnedLinks(in: target).isEmpty) else { return [:] }
    return followTabs(from: here, to: target, replacing: own)
  }

  private func followTabs(from here: SpaceMember, to target: SpaceMember, replacing own: [MobileTab]) -> [String: String] {
    if target.onPhone { phonePins.follow(pins.pinnedLinks(in: here), in: target.id) }
    let pinKeys = Dictionary(phonePins.pins(in: target.id).pinned.compactMap { pin in pin.link.map { ($0.url, pin.key) } }, uniquingKeysWith: { first, _ in first })
    let source = deck.tabs(in: here)
    var extra = own
    var twins: [String: String] = [:]
    var last: String?
    for tab in source {
      if let match = extra.firstIndex(where: { $0.url == tab.url }) {
        last = extra.remove(at: match).id
      } else if let copy = copy(tab, to: target, after: last, pinnedKey: tab.pinnedKey.flatMap { _ in pinKeys[tab.url] }) {
        last = copy
      } else {
        continue
      }
      twins[tab.id] = last
    }
    extra.forEach { apply(.close(id: $0.id)) }
    copyGroups(of: source.map(\.id), to: twins)
    return twins
  }

  private func copy(_ tab: MobileTab, to target: SpaceMember, after: String?, pinnedKey: String?) -> String? {
    let request = OpenRequest(
      url: tab.url, title: tab.title, origin: .link, isPrivate: false, after: after, selecting: false, spaceId: target.id, received: nil,
      pinnedKey: pinnedKey)
    guard let id = apply(.open(request: request))?.opened?.id else { return nil }
    if let icon = tab.faviconUrl {
      apply(.update(id: id, patch: TabPatch(url: nil, title: nil, faviconUrl: icon, themeColor: nil, snapshotFile: nil, pinnedKey: nil)))
    }
    if let name = model?.tabNames.name(of: tab.id), let made = runtime.tabsSnapshot().tabs.first(where: { $0.id == id }) {
      model?.tabNames.rename(made, to: name)
    }
    return id
  }

  private func copyGroups(of source: [String], to twins: [String: String]) {
    guard let groups = runtime.client?.core.tabGroups() else { return }
    let known = groups.list()
    let grouped = Set(known.flatMap(\.tabIds))
    let sources = Set(source)
    for group in known where !group.isPrivate {
      let fresh = group.tabIds.filter(sources.contains).compactMap { twins[$0] }.filter { !grouped.contains($0) }
      if !fresh.isEmpty { _ = try? groups.create(name: group.name, tabIds: fresh, nowMs: Date().unixMilliseconds) }
    }
  }

  @discardableResult
  private func apply(_ action: TabAction) -> TabsChange? { try? runtime.applyMobile(action) }

  private func note(_ view: SyncView?) {
    let rules = view.map { SpaceRules(tabsFollow: $0.spaceRules?.tabsFollow ?? false, lookFollows: $0.spaceRules?.lookFollows ?? true) }
    let open = runtime.client.map { runtime.currentTabsSnapshot($0).open } ?? []
    guard let noted = keeper.note(view?.profiles.map(Self.synced) ?? [], rules: rules ?? keeper.book.rules, here: deck.currentSpaceId) else { return }
    for (from, to) in noted.joined {
      let ids = open.filter { !$0.isPrivate && $0.spaceId == from }.map(\.id)
      if !ids.isEmpty { apply(.moveTabsToSpace(ids: ids, spaceId: to)) }
    }
    phonePins.join(noted.joined)
    deck.enter(noted.stays)
    if let asked = noted.asked { keeper.wait(for: asked) }
    model?.refreshTabs()
    web.profilesChanged(in: runtime.tabsSnapshot())
    changed()
    if let model, model.shell.surface != .browsing, !model.isIncognito { followComputer() }
  }

  private func followComputer() {
    guard let here = deck.member, let target = keeper.lineup.member(keeper.awaited), target.id != here.id else { return }
    show(target, landing: landing(from: here, to: target))
  }

  nonisolated static func synced(_ profile: ViewProfile) -> SyncedMember {
    SyncedMember(
      id: profile.syncId, owner: profile.loginsOwner, name: profile.name, color: profile.color, icon: profile.icon, isDefault: profile.isDefault,
      place: profile.space, isFront: profile.isFront, person: profile.person.map { SyncedPerson(name: $0.name, color: $0.color) })
  }

  nonisolated static func fill(_ view: SyncView, with lineup: SpaceLineup) -> SyncView {
    let known = Set(view.profiles.map(\.syncId))
    let extra = lineup.members.filter { $0.onPhone && !known.contains($0.id) }.map { member in
      let siblings = view.profiles.filter { ($0.space ?? $0.syncId) == member.place }
      let sibling = siblings.first(where: \.isFront) ?? siblings.first
      return ViewProfile(
        syncId: member.id, name: member.name, color: member.color, icon: member.icon, isDefault: false, theme: sibling?.theme, sendTargets: [],
        deviceTabs: [], pinned: ViewPinned(tiles: [], sections: []), bookmarks: [], history: [], loginsOwner: member.profileID, space: member.place,
        isFront: false, person: nil)
    }
    guard !extra.isEmpty else { return view }
    return SyncView(
      devices: view.devices, profiles: view.profiles + extra, logins: view.logins, loginsTruncated: view.loginsTruncated, search: view.search,
      look: view.look, spaceRules: view.spaceRules)
  }

  nonisolated static func shown(_ view: SyncView?, line: [String]) -> SyncView? {
    guard let view, !line.isEmpty else { return view }
    let shown = line.compactMap { id in view.profiles.first { $0.syncId == id } }
    guard !shown.isEmpty else { return view }
    return SyncView(
      devices: view.devices, profiles: shown, logins: view.logins, loginsTruncated: view.loginsTruncated, search: view.search, look: view.look,
      spaceRules: view.spaceRules)
  }

  static func wireProfile(_ id: String, in keeper: SpaceKeeper) -> String {
    guard SpaceBook.isPhoneMember(id) else { return id }
    let place = keeper.lineup.holding(id).place
    let here = keeper.book.synced.filter { $0.place == place }
    return (here.first(where: \.isFront) ?? here.first)?.id ?? keeper.lineup.defaultID
  }
}
