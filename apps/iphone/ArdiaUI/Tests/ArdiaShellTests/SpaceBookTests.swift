import ArdiaTestSupport
import Foundation
import Testing

@testable import ArdiaShell

@MainActor
struct SpaceBookTests {
  private let mac = [
    SyncedMember(id: "home", owner: "home", name: "Home", color: "plum", icon: "house.fill", isDefault: true),
    SyncedMember(id: "read", owner: "home", name: "Reading", color: "green"),
    SyncedMember(id: "work", owner: "work", name: "Work", color: "blue"),
  ]
  private let shared = [
    SyncedMember(id: "main", owner: "main", name: "MAIN", color: "plum", icon: "house.fill", isDefault: true, isFront: true, person: SyncedPerson(name: "Ada", color: "blue")),
    SyncedMember(id: "work", owner: "work", name: "Work", color: "blue", person: SyncedPerson(name: "Max", color: nil)),
    SyncedMember(id: "main-max", owner: "work", name: "MAIN", color: "plum", icon: "house.fill", place: "main"),
  ]
  private let school = PhoneProfile(id: "school", name: "School", color: "yellow")

  private func member(_ id: String, _ profile: String, name: String = "old", at place: String) -> PhoneMember {
    PhoneMember(id: id, profileID: profile, name: name, color: "red", icon: "star.fill", place: place)
  }

  @Test func aPhoneWithoutSyncHasOneProfileInOneSpace() {
    let lineup = SpaceLineup(SpaceBook())
    #expect(SpaceBook().isPlain)
    #expect(lineup.profiles.map(\.id) == [SpaceBook.homeProfile])
    #expect(lineup.line.map(\.id) == [SpaceBook.homeSpace])
    #expect(lineup.webProfile(of: nil) == nil)
  }

  @Test func spacesThatShareLoginsBelongToOneProfile() {
    let lineup = SpaceLineup(SpaceBook(synced: mac))
    #expect(lineup.profiles.map(\.id) == ["home", "work"])
    #expect(lineup.members.filter { $0.profileID == "home" }.map(\.id) == ["home", "read"])
    #expect(lineup.holding("gone").id == "home")
  }

  @Test func aSpaceWithTwoProfilesIsOneSpaceAndShowsOneOfThem() throws {
    let book = SpaceBook(synced: shared)
    let lineup = SpaceLineup(book)
    #expect(lineup.line.map(\.id) == ["main", "work"])
    #expect(lineup.profiles.map(\.name) == ["Ada", "Max"])
    let switched = book.entering(try #require(lineup.member(at: "main", profile: "work")))
    #expect(SpaceLineup(switched).line.map(\.id) == ["main-max", "work"])
  }

  @Test func aProfileThePhonePutsInASyncedSpaceWearsThatSpacesLook() {
    var book = SpaceBook(profiles: [SpaceBook.home, school], members: [SpaceBook.homeMember, member("mine", "school", at: "main")], synced: shared)
    #expect(SpaceLineup(book).member("mine")?.name == "MAIN")
    book.rules.lookFollows = false
    #expect(SpaceLineup(book).member("mine")?.name == "old")
  }

  @Test func theComputersMemberTakesThePlaceOfTheOneThePhoneMade() throws {
    var book = SpaceBook(members: [SpaceBook.homeMember, member("mine", "main", at: "work")], synced: shared)
    book = book.entering(try #require(SpaceLineup(book).member("mine")))
    let arrived = SyncedMember(id: "work-ada", owner: "main", name: "Work", color: "blue", place: "work", isFront: true)
    let noted = book.noting(shared + [arrived], rules: SpaceRules())
    #expect(noted.joined == ["mine": "work-ada"])
    #expect(noted.book.current == "work-ada")
    #expect(noted.book.fronts["work"] == "work-ada")
    #expect(noted.chosen.isEmpty)
  }

  @Test func onlyANewChoiceOnTheComputerMovesThePhone() throws {
    var book = SpaceBook(synced: shared)
    book = book.entering(try #require(SpaceLineup(book).member("main-max")))
    #expect(book.noting(shared, rules: SpaceRules()).chosen.isEmpty)
    let turned = shared.map { member in
      var member = member
      member.isFront = member.id == "main-max"
      return member
    }
    #expect(book.noting(turned, rules: SpaceRules()).chosen == ["main": "main-max"])
  }

  @Test func everyProfileButTheDefaultOneKeepsItsOwnLogins() {
    let book = SpaceBook(profiles: [SpaceBook.home, school], members: [SpaceBook.homeMember, member("notes", "school", at: "home")], synced: mac)
    let lineup = SpaceLineup(book)
    #expect(lineup.webProfile(of: "notes") == "school")
    #expect(lineup.webProfile(of: "work") == "work")
    #expect(lineup.webProfile(of: "read") == nil)
  }

  @Test func loginsOfASyncedProfileAreRememberedAfterSyncStops() {
    let book = SpaceBook().noting(mac, rules: SpaceRules()).book.noting([], rules: SpaceRules()).book
    #expect(book.syncedOwners == ["home", "work"])
  }

  @Test func switchingTheProfileKeepsTheSpaceAndSurvivesARestart() throws {
    let defaults = ScratchDefaults()
    let keeper = SpaceKeeper(defaults: defaults)
    let home = keeper.lineup.holding(nil)
    let profile = keeper.createProfile(name: "  School  ", color: "yellow")
    let target = keeper.member(for: home, profile: profile)
    keeper.enter(target.id)
    #expect(target.place == home.place)
    #expect(SpaceBook.isPhoneMember(target.id))
    #expect(keeper.member(for: home, profile: profile) == target)
    let reopened = SpaceKeeper(defaults: defaults)
    #expect(reopened.lineup.line.map(\.id) == [target.id])
    #expect(reopened.lineup.profiles.map(\.name) == [SpaceBook.home.name, "School"])
    #expect(!reopened.tells(target))
  }

  @Test func deletingAProfileLeavesTheSpaceToTheOthers() {
    let keeper = SpaceKeeper(defaults: ScratchDefaults())
    let profile = keeper.createProfile(name: "School", color: nil)
    keeper.enter(keeper.member(for: keeper.lineup.holding(nil), profile: profile).id)
    #expect(!keeper.canDelete(profile: SpaceBook.homeProfile))
    keeper.deleteProfile(profile)
    #expect(keeper.book.isPlain)
    #expect(keeper.lineup.line.map(\.id) == [SpaceBook.homeSpace])
  }

  @Test func theComputersChoiceForTheOpenSpaceWaitsAndOthersApplyAtOnce() {
    let keeper = SpaceKeeper(defaults: ScratchDefaults())
    _ = keeper.note(shared, rules: SpaceRules(), here: nil)
    keeper.enter("main")
    #expect(keeper.note(shared, rules: SpaceRules(), here: "main") == nil)
    let turned = shared.map { member in
      var member = member
      member.isFront = member.id == "main-max"
      return member
    }
    let noted = keeper.note(turned, rules: SpaceRules(), here: "main")
    #expect(noted?.stays.id == "main")
    #expect(noted?.asked?.id == "main-max")
    #expect(keeper.awaited == "main-max")
    keeper.enter("work")
    #expect(keeper.lineup.line.map(\.id) == ["main-max", "work"])
  }

  @Test func favouritesBelongToThePersonAndPinnedTabsToTheMember() async {
    let pins = PhonePins(defaults: ScratchDefaults())
    _ = await pins.pin(url: "https://a.test/", title: "A", at: .favorites, in: "one")
    _ = await pins.pin(url: "https://b.test/", title: "B", at: .pinned, in: "one")
    let shown = pins.pins(favorites: ["one", "two"], pinned: "two")
    #expect(shown.favorites.map(\.title) == ["A"])
    #expect(shown.pinned.isEmpty)
    pins.join(["one": "three"])
    #expect(pins.pins(in: "three").pinned.map(\.title) == ["B"])
    pins.drop(["three"])
    #expect(pins.pins(in: "three").favorites.isEmpty)
  }

  @Test func pinnedTabsFollowAListAndKeepThePinsTheyHave() async {
    let pins = PhonePins(defaults: ScratchDefaults())
    let kept = await pins.pin(url: "https://a.test/", title: "A", at: .pinned, in: "space")
    _ = await pins.pin(url: "https://old.test/", title: "Old", at: .pinned, in: "space")
    pins.follow([SideLink(key: "x", title: "B", url: "https://b.test/"), SideLink(key: "y", title: "A", url: "https://a.test/")], in: "space")
    #expect(pins.pins(in: "space").pinned.map(\.title) == ["B", "A"])
    #expect(pins.pins(in: "space").pinned.last?.key == kept)
  }
}
