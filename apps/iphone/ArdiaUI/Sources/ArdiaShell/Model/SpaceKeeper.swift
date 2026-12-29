import Foundation
import Observation

@Observable
public final class SpaceKeeper {
  static let key = "ArdiaSpaceBook"

  public private(set) var book: SpaceBook
  public private(set) var lineup: SpaceLineup
  @ObservationIgnored public private(set) var awaited: String?
  @ObservationIgnored private let defaults: UserDefaults
  @ObservationIgnored private let makeID: () -> String

  public init(defaults: UserDefaults = .standard, makeID: @escaping () -> String = { UUID().uuidString.lowercased() }) {
    self.defaults = defaults
    self.makeID = makeID
    let saved = defaults.data(forKey: Self.key).flatMap { try? JSONDecoder().decode(SpaceBook.self, from: $0) } ?? SpaceBook()
    book = saved
    lineup = SpaceLineup(saved)
  }

  public func enter(_ id: String) {
    guard let member = lineup.member(id) else { return }
    var next = book
    if let waiting = lineup.member(awaited), waiting.place != member.place { next = next.entering(waiting) }
    awaited = nil
    put(next.entering(member))
  }

  public func wait(for member: SpaceMember) { awaited = member.id }

  public func member(for place: SpaceMember, profile id: String) -> SpaceMember {
    if let known = lineup.member(at: place.place, profile: id) { return known }
    let made = PhoneMember(
      id: SpaceBook.memberPrefix + makeID(), profileID: id, name: place.name, color: place.color, icon: place.icon, place: place.place)
    var next = book
    next.members.append(made)
    put(next)
    return lineup.holding(made.id)
  }

  public func createProfile(name: String, color: String?) -> String {
    let id = makeID()
    let tidy = String(name.trimmingCharacters(in: .whitespacesAndNewlines).prefix(SpaceBook.mostName))
    var next = book
    next.profiles.append(PhoneProfile(id: id, name: tidy.isEmpty ? String(localized: "Profile") : tidy, color: color))
    put(next)
    return id
  }

  public func canDelete(profile id: String) -> Bool {
    id != SpaceBook.homeProfile && book.profiles.contains { $0.id == id }
  }

  public func deleteProfile(_ id: String) {
    guard canDelete(profile: id) else { return }
    put(book.without(profile: id))
  }

  public func isSynced(owner: String) -> Bool { book.synced.contains { $0.owner == owner } }

  public func tells(_ member: SpaceMember) -> Bool {
    book.synced.contains { $0.place == member.place } && isSynced(owner: member.profileID)
  }

  public var keptWebProfiles: Set<String> { Set(book.profiles.map(\.id)).union(book.syncedOwners) }

  public struct Noted {
    public let joined: [String: String]
    public let stays: SpaceMember
    public let asked: SpaceMember?
  }

  public func note(_ synced: [SyncedMember], rules: SpaceRules, here: String?) -> Noted? {
    guard synced != book.synced || rules != book.rules else { return nil }
    let place = lineup.holding(here ?? book.current).place
    let wasHere = lineup.holding(here ?? book.current).id
    let pending = awaited
    let noted = book.noting(synced, rules: rules)
    put(noted.book)
    let stays = lineup.member(noted.joined[wasHere] ?? wasHere) ?? lineup.line.first { $0.place == place } ?? lineup.holding(nil)
    let asked = lineup.member(noted.chosen[stays.place] ?? pending).flatMap { $0.id != stays.id && $0.place == stays.place ? $0 : nil }
    var next = book
    for (place, id) in noted.chosen where place != stays.place { next.fronts[place] = id }
    put(next.entering(stays))
    awaited = asked?.id
    return Noted(joined: noted.joined, stays: stays, asked: asked)
  }

  private func put(_ next: SpaceBook) {
    guard next != book else { return }
    book = next
    lineup = SpaceLineup(next)
    if let data = try? JSONEncoder().encode(next) { defaults.set(data, forKey: Self.key) }
  }
}
