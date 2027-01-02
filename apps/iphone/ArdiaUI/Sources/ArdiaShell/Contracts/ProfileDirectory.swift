import ArdiaDesign
import Observation
import SwiftUI

nonisolated public struct ProfileEntry: Identifiable, Hashable, Sendable {
  public var id: String
  public var name: String
  public var look: SpaceLook
  public var canDelete: Bool

  public init(id: String, name: String, look: SpaceLook, canDelete: Bool = false) {
    self.id = id
    self.name = name
    self.look = look
    self.canDelete = canDelete
  }

  public var initial: String { name.first.map { String($0).uppercased() } ?? "" }
}

@MainActor
public protocol ProfileDirectory: AnyObject, Observable {
  var profiles: [ProfileEntry] { get }
  var currentProfileID: String? { get }
  func selectProfile(id: String)
  func createProfile(name: String)
  func deleteProfile(id: String)
}

extension ProfileDirectory {
  public var currentProfile: ProfileEntry? {
    let id = currentProfileID
    return profiles.first { $0.id == id }
  }
}

nonisolated extension EnvironmentValues {
  @Entry public var profileDirectory: (any ProfileDirectory)?
}
