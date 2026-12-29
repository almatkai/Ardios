import ArdiaDesign
import ArdiaShell

nonisolated enum SidebarZone: Hashable, Sendable {
  case open
  case pinned
  case favorites

  var spot: PinSpot? {
    switch self {
    case .open: nil
    case .pinned: .pinned
    case .favorites: .favorites
    }
  }
}

nonisolated enum SidebarLoad: Hashable, Sendable {
  case tab(CoreTab)
  case pin(SidePin, from: SidebarZone)

  var from: SidebarZone {
    switch self {
    case .tab: .open
    case .pin(_, let zone): zone
    }
  }

  func lands(in zone: SidebarZone) -> Bool {
    guard zone != from else { return false }
    switch self {
    case .tab(let tab): return SidebarLine.canPin(tab)
    case .pin(let pin, _): return pin.link != nil
    }
  }
}

nonisolated enum SidebarCell: Hashable, Sendable, Identifiable {
  case tab(CoreTab, inGroup: Bool)
  case group(TabGroupEntry)

  var id: String {
    switch self {
    case .tab(let tab, _): "tab:" + tab.id
    case .group(let group): "group:" + group.id
    }
  }
}

nonisolated struct SidebarLine: Hashable, Sendable {
  var pins: SidePins
  var opened: [String: String]
  var cells: [SidebarCell]
  var tabCount: Int

  init(tabs: [CoreTab], groups: [TabGroupEntry], pins: SidePins, opened: [String: String]) {
    self.pins = pins
    self.opened = opened
    let held = Set(opened.values)
    let loose = tabs.filter { !held.contains($0.id) }
    let byID = Dictionary(loose.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
    var cells: [SidebarCell] = []
    for slot in TabGroupLayout.arranged(loose.map(\.id), groups: groups) {
      if slot.startsGroup, let group = slot.group { cells.append(.group(group)) }
      if slot.group?.isCollapsed != true, let tab = byID[slot.tabID] { cells.append(.tab(tab, inGroup: slot.group != nil)) }
    }
    self.cells = cells
    tabCount = loose.count
  }

  func isLit(_ pin: SidePin, selected: String?) -> Bool {
    guard let selected else { return false }
    return pin.links.contains { opened[$0.key] == selected }
  }

  static func canPin(_ tab: CoreTab) -> Bool {
    let url = tab.url.lowercased()
    return !tab.isPrivate && (url.hasPrefix("https://") || url.hasPrefix("http://"))
  }

  var holds: String {
    let tabs = TabGroupCopy.tabCount(tabCount)
    return pins.pinned.isEmpty ? tabs : tabs + ", " + SidebarCopy.pinned(pins.pinned.count)
  }
}
