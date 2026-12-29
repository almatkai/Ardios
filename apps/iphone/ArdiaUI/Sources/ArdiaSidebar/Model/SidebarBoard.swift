import ArdiaDesign
import ArdiaShell
import Observation
import SwiftUI

@Observable
final class SidebarBoard {
  @ObservationIgnored var load: SidebarLoad?
  var naming: CoreTab?
  var turnedForward = true

  func select(_ tab: CoreTab, in model: AppModel) {
    model.sidebar.close()
    model.selectTab(id: tab.id)
  }

  func open(_ link: SideLink, in model: AppModel) {
    model.sidebar.close()
    model.haptics.play(model.openPinned(link.pinnedLink) ? .selection : .error)
  }

  func openAll(_ links: [SideLink], in model: AppModel) {
    model.sidebar.close()
    for link in links.reversed() where !model.openPinned(link.pinnedLink) { model.haptics.play(.error) }
  }

  func newTab(incognito: Bool, in model: AppModel) {
    model.sidebar.close()
    model.openSearch(SearchSession(anchor: nil, incognito: incognito))
  }

  func present(_ route: SheetRoute, in model: AppModel) {
    model.sidebar.close()
    model.send(.present(route))
  }

  func showCards(in model: AppModel) {
    model.sidebar.closeAtOnce()
    model.send(.openDeck)
  }

  func closeWithUndo(_ tab: CoreTab, in model: AppModel, actions: (any SidebarActions)?) {
    let selected = model.tabs.selectedId
    guard let actions, actions.closeTab(tab.id) else {
      model.closeTab(id: tab.id)
      return
    }
    guard !tab.isPrivate else { return }
    model.toasts.show(Toast(key: "sidebarClosed", title: SidebarCopy.closed, systemImage: "xmark", action: Toast.Action(title: SidebarCopy.undo) { [weak model] in
      guard actions.reopenTab(tab.id, selecting: selected), selected == tab.id, let model else { return }
      model.selectTab(id: model.tabs.selectedId)
    }))
  }

  func land(_ load: SidebarLoad, in zone: SidebarZone, space: String?, model: AppModel, store: (any SidePinStore)?) {
    guard let store, load.lands(in: zone) else { return }
    Task {
      let done: Bool
      switch (load, zone.spot) {
      case (.tab(let tab), let spot?):
        let title = model.tabNames.name(of: tab.id) ?? (tab.title.isEmpty ? model.core.displayUrl(tab.url).host : tab.title)
        let key = await store.pin(url: tab.url, title: title, at: spot, in: space)
        if let key { model.tie(tab: tab.id, to: PinnedLink(key: key, url: tab.url)) }
        done = key != nil
      case (.pin(let pin, _), let spot?): done = await store.move(pin.key, to: spot, in: space)
      case (.pin(let pin, _), nil): done = await store.unpin(pin.key, in: space)
      case (.tab, nil): return
      }
      if done {
        model.haptics.play(.snap)
      } else {
        model.toasts.show(Toast(key: "sidebarPins", title: SidebarCopy.pinFailed, tone: .warning, outcome: .error))
      }
    }
  }

  func bookmark(_ tab: CoreTab, in model: AppModel) {
    Task {
      switch await model.saveBookmark(tab.url, tab.title) {
      case .added: model.toasts.show(Toast(key: "sidebarBookmark", title: SidebarCopy.bookmarked, systemImage: "star.fill"))
      case .waiting: model.toasts.show(Toast(key: "sidebarBookmark", title: SidebarCopy.bookmarkWaiting, systemImage: "star.fill"))
      case .failed: model.toasts.show(Toast(key: "sidebarBookmark", title: SidebarCopy.bookmarkFailed, tone: .warning, outcome: .error))
      }
    }
  }
}
