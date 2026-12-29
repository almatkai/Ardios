import Foundation

nonisolated public struct PhoneProfile: Codable, Hashable, Sendable {
  public var id: String
  public var name: String
  public var color: String?

  public init(id: String, name: String, color: String?) {
    self.id = id
    self.name = name
    self.color = color
  }
}

nonisolated public struct PhoneMember: Codable, Hashable, Sendable {
  public var id: String
  public var profileID: String
  public var name: String
  public var color: String?
  public var icon: String?
  public var place: String

  public init(id: String, profileID: String, name: String, color: String?, icon: String?, place: String) {
    self.id = id
    self.profileID = profileID
    self.name = name
    self.color = color
    self.icon = icon
    self.place = place
  }
}

nonisolated public struct SyncedPerson: Codable, Hashable, Sendable {
  public var name: String
  public var color: String?

  public init(name: String, color: String?) {
    self.name = name
    self.color = color
  }
}

nonisolated public struct SyncedMember: Codable, Hashable, Sendable {
  public var id: String
  public var owner: String
  public var name: String
  public var color: String?
  public var icon: String?
  public var isDefault: Bool
  public var place: String
  public var isFront: Bool
  public var person: SyncedPerson?

  public init(
    id: String, owner: String, name: String, color: String? = nil, icon: String? = nil, isDefault: Bool = false, place: String? = nil,
    isFront: Bool = false, person: SyncedPerson? = nil
  ) {
    self.id = id
    self.owner = owner.isEmpty ? id : owner
    self.name = name
    self.color = color
    self.icon = icon
    self.isDefault = isDefault
    self.place = place ?? id
    self.isFront = isFront
    self.person = person
  }
}

nonisolated public struct SpaceRules: Codable, Hashable, Sendable {
  public var tabsFollow: Bool
  public var lookFollows: Bool

  public init(tabsFollow: Bool = false, lookFollows: Bool = true) {
    self.tabsFollow = tabsFollow
    self.lookFollows = lookFollows
  }
}

nonisolated public struct SpaceMember: Hashable, Sendable, Identifiable {
  public var id: String
  public var profileID: String
  public var name: String
  public var color: String?
  public var icon: String?
  public var onPhone: Bool
  public var place: String

  public init(id: String, profileID: String, name: String, color: String?, icon: String?, onPhone: Bool, place: String) {
    self.id = id
    self.profileID = profileID
    self.name = name
    self.color = color
    self.icon = icon
    self.onPhone = onPhone
    self.place = place
  }
}

nonisolated public struct SpaceBook: Codable, Hashable, Sendable {
  public static let homeProfile = "phone-home"
  public static let homeSpace = "phone-home-space"
  public static let memberPrefix = "phone-space-"
  public static let mostName = 40

  public var profiles: [PhoneProfile]
  public var members: [PhoneMember]
  public var synced: [SyncedMember]
  public var fronts: [String: String]
  public var current: String?
  public var rules: SpaceRules
  public var syncedOwners: Set<String>

  public init(
    profiles: [PhoneProfile] = [Self.home], members: [PhoneMember] = [Self.homeMember], synced: [SyncedMember] = [],
    fronts: [String: String] = [:], current: String? = nil, rules: SpaceRules = SpaceRules(), syncedOwners: Set<String> = []
  ) {
    self.profiles = profiles
    self.members = members
    self.synced = synced
    self.fronts = fronts
    self.current = current
    self.rules = rules
    self.syncedOwners = syncedOwners
  }

  public static let home = PhoneProfile(id: homeProfile, name: String(localized: "Personal"), color: "plum")
  public static let homeMember = PhoneMember(
    id: homeSpace, profileID: homeProfile, name: String(localized: "Home"), color: "plum", icon: "star.fill", place: homeSpace)

  public static func isPhoneMember(_ id: String) -> Bool { id == homeSpace || id.hasPrefix(memberPrefix) }

  public var isPlain: Bool { synced.isEmpty && profiles.count <= 1 && members.count <= 1 }
  public var defaultOwner: String? { (synced.first(where: \.isDefault) ?? synced.first)?.owner }

  public func entering(_ member: SpaceMember) -> SpaceBook {
    var book = self
    book.current = member.id
    book.fronts[member.place] = member.id
    return book
  }

  public func without(_ gone: Set<String>) -> SpaceBook {
    var book = self
    book.members.removeAll { gone.contains($0.id) }
    book.fronts = fronts.filter { !gone.contains($0.value) }
    if let current, gone.contains(current) { book.current = nil }
    return book
  }

  public func without(profile id: String) -> SpaceBook {
    var book = without(Set(members.filter { $0.profileID == id }.map(\.id)))
    book.profiles.removeAll { $0.id == id }
    return book
  }

  public struct Noted: Hashable, Sendable {
    public var book: SpaceBook
    public var joined: [String: String]
    public var chosen: [String: String]
  }

  public func noting(_ next: [SyncedMember], rules: SpaceRules) -> Noted {
    let placeOf = Dictionary(next.map { ($0.id, $0.place) }, uniquingKeysWith: { first, _ in first })
    let settled = members.map { member in
      var member = member
      member.place = placeOf[member.place] ?? member.place
      return member
    }
    var joined: [String: String] = [:]
    for mine in settled {
      if let twin = next.first(where: { $0.place == mine.place && $0.owner == mine.profileID }) { joined[mine.id] = twin.id }
    }
    let before = Set(synced.filter(\.isFront).map(\.id))
    let arrived = Set(joined.values)
    var chosen: [String: String] = [:]
    for member in next where member.isFront && !before.contains(member.id) && !arrived.contains(member.id) { chosen[member.place] = member.id }
    var book = self
    book.members = settled.filter { joined[$0.id] == nil }
    book.synced = next
    book.fronts = Dictionary(fronts.map { (placeOf[$0.key] ?? $0.key, joined[$0.value] ?? $0.value) }, uniquingKeysWith: { _, last in last })
    book.current = current.map { joined[$0] ?? $0 }
    book.rules = rules
    book.syncedOwners = syncedOwners.union(next.map(\.owner))
    return Noted(book: book, joined: joined, chosen: chosen)
  }
}

nonisolated public struct SpaceLineup: Hashable, Sendable {
  public struct Person: Hashable, Sendable, Identifiable {
    public var id: String
    public var name: String
    public var color: String?
    public var onPhone: Bool
  }

  public let profiles: [Person]
  public let members: [SpaceMember]
  public let line: [SpaceMember]
  public let defaultID: String
  public let sharedLogins: String

  public init(_ book: SpaceBook) {
    let alone = book.synced.isEmpty
    var owners: [String] = []
    for member in book.synced where !owners.contains(member.owner) { owners.append(member.owner) }
    var people = owners.map { owner in
      let own = book.synced.filter { $0.owner == owner }
      let named = own.first { $0.id == owner } ?? own[0]
      let person = own.lazy.compactMap(\.person).first
      let name = person?.name ?? (owner == book.defaultOwner ? SpaceBook.home.name : named.name)
      return Person(id: owner, name: name, color: person?.color ?? named.color, onPhone: false)
    }
    people += book.profiles.filter { alone || $0.id != SpaceBook.homeProfile }.map { Person(id: $0.id, name: $0.name, color: $0.color, onPhone: true) }
    if people.isEmpty { people = [Person(id: SpaceBook.homeProfile, name: SpaceBook.home.name, color: SpaceBook.home.color, onPhone: true)] }
    var members = book.synced.map {
      SpaceMember(id: $0.id, profileID: $0.owner, name: $0.name, color: $0.color, icon: $0.icon, onPhone: false, place: $0.place)
    }
    members += Self.phoneMembers(book, people: people.map(\.id), alone: alone)
    if members.isEmpty {
      let home = SpaceBook.homeMember
      members = [SpaceMember(id: home.id, profileID: people[0].id, name: home.name, color: home.color, icon: home.icon, onPhone: true, place: home.place)]
    }
    var places: [String] = []
    for member in members where !places.contains(member.place) { places.append(member.place) }
    profiles = people
    self.members = members
    line = places.compactMap { place in
      let here = members.filter { $0.place == place }
      let chosen = book.fronts[place] ?? book.synced.first { $0.place == place && $0.isFront }?.id
      return here.first { $0.id == chosen } ?? here.first
    }
    defaultID = book.synced.first(where: \.isDefault)?.id ?? members[0].id
    sharedLogins = book.defaultOwner ?? SpaceBook.homeProfile
  }

  private static func phoneMembers(_ book: SpaceBook, people: [String], alone: Bool) -> [SpaceMember] {
    let stranger = book.defaultOwner ?? (people.contains(SpaceBook.homeProfile) ? SpaceBook.homeProfile : people[0])
    var taken = Set(book.synced.map { [$0.place, $0.owner] })
    let kept = book.members.filter { alone || $0.id != SpaceBook.homeSpace }
    let strays = kept.filter { !people.contains($0.profileID) }.map { member in
      var member = member
      member.profileID = stranger
      return member
    }
    return (kept.filter { people.contains($0.profileID) } + strays).filter { taken.insert([$0.place, $0.profileID]).inserted }.map { member in
      let siblings = book.synced.filter { $0.place == member.place }
      let look = book.rules.lookFollows ? siblings.first(where: \.isFront) ?? siblings.first : nil
      return SpaceMember(
        id: member.id, profileID: member.profileID, name: look?.name ?? member.name, color: look == nil ? member.color : look?.color,
        icon: look == nil ? member.icon : look?.icon, onPhone: true, place: member.place)
    }
  }

  public func member(_ id: String?) -> SpaceMember? { id.flatMap { id in members.first { $0.id == id } } }

  public func holding(_ id: String?) -> SpaceMember { member(id) ?? member(defaultID) ?? members[0] }

  public func members(at place: String) -> [SpaceMember] { members.filter { $0.place == place } }

  public func member(at place: String, profile id: String) -> SpaceMember? { members.first { $0.place == place && $0.profileID == id } }

  public func line(showing member: SpaceMember) -> [SpaceMember] { line.map { $0.place == member.place ? member : $0 } }

  public func webProfile(of space: String?) -> String? {
    let owner = holding(space).profileID
    return owner == sharedLogins || owner == SpaceBook.homeProfile ? nil : owner
  }
}
