import ArdiaCoreKit
import ArdiaDeck
import ArdiaShell
import ArdiaTestSupport
@testable import ArdiaWeb
import Foundation
import Testing
@testable import ArdiaRuntime

@Suite("Profiles inside a Space", .timeLimit(.minutes(1)))
struct LiveProfilesTests {
  private struct Phone {
    let model: AppModel
    let deck: LiveDeckSource
    let pins: LiveSidePins
    let profiles: LiveProfiles
  }

  private func phone(_ runtime: CoreRuntime, paths: CorePaths) -> Phone {
    let defaults = ScratchDefaults()
    let keeper = SpaceKeeper(defaults: defaults)
    let phonePins = PhonePins(defaults: defaults)
    let model = AppModel(core: runtime)
    let web = WebSession(
      snapshots: TabSnapshotStore(directory: nil), downloads: DownloadCenter(directory: nil), sessions: SessionStateStore(directory: nil))
    let deck = LiveDeckSource(runtime: runtime, model: model, tabsInUse: { [] }, keeper: keeper)
    let sync = SyncCoordinator(runtime: runtime, paths: paths, deviceName: "Test")
    let pins = LiveSidePins(sync: sync, keeper: keeper, phone: phonePins)
    let profiles = LiveProfiles(
      keeper: keeper, runtime: runtime, model: model, deck: deck, sync: sync, pins: pins, phonePins: phonePins, web: web)
    return Phone(model: model, deck: deck, pins: pins, profiles: profiles)
  }

  @Test("A new profile keeps the Space, copies its tabs once and gets its own logins; deleting it brings the first one back")
  func switching() async throws {
    let scratch = try Scratch()
    defer { scratch.remove() }
    let (runtime, _) = await scratch.openRuntime()
    let phone = phone(runtime, paths: scratch.paths)
    try runtime.apply(.open(url: "https://a.example/", isPrivate: false, fromAnotherApp: false), nowMs: 1)
    phone.model.refreshTabs()
    _ = await phone.pins.pin(url: "https://fav.example/", title: "Fav", at: .favorites, in: nil)
    _ = await phone.pins.pin(url: "https://pin.example/", title: "Pin", at: .pinned, in: nil)
    let home = try #require(phone.profiles.currentProfileID)
    let original = try #require(runtime.tabsSnapshot().tabs.first)

    phone.profiles.createProfile(name: "School")
    let school = try #require(phone.profiles.currentProfile)
    #expect(school.name == "School" && school.canDelete)
    #expect(phone.deck.snapshot.spaces.count == 1)
    let member = try #require(phone.deck.member)
    let copied = phone.deck.tabs(in: member)
    #expect(copied.map(\.url) == ["https://a.example/"] && copied.first?.id != original.id)
    #expect(phone.profiles.keeper.lineup.webProfile(of: member.id) == school.id)
    #expect(phone.pins.pins(in: member.id).favorites.isEmpty)
    #expect(phone.pins.pins(in: member.id).pinned.map(\.title) == ["Pin"])

    phone.profiles.selectProfile(id: home)
    phone.profiles.selectProfile(id: school.id)
    #expect(phone.deck.tabs(in: member).count == 1)

    phone.profiles.deleteProfile(id: school.id)
    #expect(phone.profiles.currentProfileID == home)
    #expect(runtime.tabsSnapshot().tabs.map(\.id) == [original.id])
    await runtime.close()
  }

  private func profile(_ id: String, owner: String, space: String? = nil, isFront: Bool = false) -> ViewProfile {
    ViewProfile(
      syncId: id, name: id, color: nil, icon: nil, isDefault: id == "home", theme: nil, sendTargets: [], deviceTabs: [],
      pinned: ViewPinned(tiles: [], sections: []), bookmarks: [], history: [], loginsOwner: owner, space: space, isFront: isFront, person: nil)
  }

  @Test("A profile only the phone has stays out of what the computer receives")
  func phoneMembersStayOnThePhone() {
    let view = SyncView(
      devices: [], profiles: [profile("home", owner: "home", isFront: true), profile("work", owner: "work")], logins: [], loginsTruncated: false,
      search: nil, look: nil, spaceRules: nil)
    let keeper = SpaceKeeper(defaults: ScratchDefaults())
    _ = keeper.note(view.profiles.map(LiveProfiles.synced), rules: SpaceRules(), here: nil)
    let mine = keeper.member(for: keeper.lineup.holding("work"), profile: keeper.createProfile(name: "School", color: nil))
    let filled = LiveProfiles.fill(view, with: keeper.lineup)
    #expect(filled.profiles.map(\.syncId) == ["home", "work", mine.id])
    #expect(LiveProfiles.wireProfile(mine.id, in: keeper) == "work")
    #expect(LiveProfiles.wireProfile("home", in: keeper) == "home")
    #expect(LiveLoginVault.decision(in: filled, space: mine.id, origin: "https://a.example", username: "a") == .none)
    #expect(LiveProfiles.shown(filled, line: ["home", mine.id])?.profiles.map(\.syncId) == ["home", mine.id])
  }
}
