import Foundation

nonisolated enum SidebarCopy {
  static let incognito = String(localized: "Incognito")
  static let tabs = String(localized: "Tabs")
  static let library = String(localized: "Library")
  static let downloads = String(localized: "Downloads")
  static let settings = String(localized: "Settings")
  static let newTab = String(localized: "New Tab")
  static let newIncognitoTab = String(localized: "New Incognito Tab")
  static let tabCards = String(localized: "Tab Cards")
  static let reopen = String(localized: "Reopen Closed Tab")
  static let dragFavorites = String(localized: "Drag favorites here")
  static let pinTab = String(localized: "Pin Tab")
  static let addFavorite = String(localized: "Add to Favorites")
  static let addBookmark = String(localized: "Add to Bookmarks")
  static let moveToPinned = String(localized: "Move to Pinned")
  static let moveToFavorites = String(localized: "Move to Favorites")
  static let unpin = String(localized: "Unpin")
  static let pin = String(localized: "Pin")
  static let favorite = String(localized: "Favorite")
  static let close = String(localized: "Close")
  static let closeTab = String(localized: "Close Tab")
  static let rename = String(localized: "Rename…")
  static let renameTitle = String(localized: "Rename Tab")
  static let name = String(localized: "Name")
  static let save = String(localized: "Save")
  static let cancel = String(localized: "Cancel")
  static let openAll = String(localized: "Open All")
  static let spaces = String(localized: "Spaces")
  static let closed = String(localized: "Tab Closed")
  static let undo = String(localized: "Undo")
  static let bookmarked = String(localized: "Added to Bookmarks")
  static let bookmarkWaiting = String(localized: "Saved for your Mac’s Bookmarks")
  static let bookmarkFailed = String(localized: "Couldn’t Add Bookmark")
  static let pinFailed = String(localized: "Couldn’t Change Pins")
  static let hideSidebar = String(localized: "Hide Sidebar")
  static let sidebarWidth = String(localized: "Sidebar Width")

  static let profile = String(localized: "Profile")
  static let newProfile = String(localized: "New Profile…")
  static let newProfileTitle = String(localized: "New Profile")
  static let newProfileNote = String(localized: "Sites you sign in to here stay separate from your other profiles.")
  static let create = String(localized: "Create")
  static let deleteProfileNote = String(localized: "Its tabs close and it is signed out of every site on this iPhone.")
  static let delete = String(localized: "Delete")

  static func deleteProfile(_ name: String) -> String {
    String(localized: "Delete “\(name)”")
  }

  static func pinned(_ count: Int) -> String {
    String(localized: "\(count) pinned")
  }
}
