#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI
import UniformTypeIdentifiers

struct SidebarContext {
  let board: SidebarBoard
  let model: AppModel
  let store: (any SidePinStore)?
  let actions: (any SidebarActions)?
  let grouping: (any TabGrouping)?
  let spaceID: String?
  let line: SidebarLine
  let incognito: Bool

  var selectedID: String? { model.tabs.selectedId }

  func tab(for pin: SidePin) -> CoreTab? {
    guard let key = pin.link?.key, let id = line.opened[key] else { return nil }
    return model.tabs.tabs.first { $0.id == id }
  }

  func land(_ load: SidebarLoad, in zone: SidebarZone) {
    board.land(load, in: zone, space: spaceID, model: model, store: store)
  }

  func title(of tab: CoreTab) -> String {
    if let name = model.tabNames.name(of: tab.id) { return name }
    if !tab.title.isEmpty { return tab.title }
    let display = model.core.displayUrl(tab.url)
    let host = display.hostUnicode.isEmpty ? display.host : display.hostUnicode
    return host.isEmpty ? SidebarCopy.newTab : host
  }
}

struct PinMenuItems: View {
  let load: SidebarLoad
  let context: SidebarContext

  var body: some View {
    let isOpen = load.from == .open
    if load.lands(in: .pinned) {
      Button(isOpen ? SidebarCopy.pinTab : SidebarCopy.moveToPinned, systemImage: "pin") { context.land(load, in: .pinned) }
    }
    if load.lands(in: .favorites) {
      Button(isOpen ? SidebarCopy.addFavorite : SidebarCopy.moveToFavorites, systemImage: "star") { context.land(load, in: .favorites) }
    }
    if !isOpen, load.lands(in: .open) {
      Button(SidebarCopy.unpin, systemImage: "pin.slash") { context.land(load, in: .open) }
    }
  }
}

struct SideDragSource: ViewModifier {
  let load: SidebarLoad
  let url: String?
  let board: SidebarBoard
  let core: any CoreServices

  func body(content: Content) -> some View {
    if let url, let link = DroppedLink.url(url) {
      content.onDrag {
        board.load = load
        return NSItemProvider(object: core.cleanLink(link).url as NSURL)
      }
    } else {
      content
    }
  }
}

struct SideDropZone: ViewModifier {
  let zone: SidebarZone
  let context: SidebarContext
  @Binding var isTargeted: Bool

  func body(content: Content) -> some View {
    content.onDrop(of: [.url], isTargeted: $isTargeted) { _ in
      guard let load = context.board.load, load.lands(in: zone) else { return false }
      context.board.load = nil
      context.land(load, in: zone)
      return true
    }
  }
}
#endif
