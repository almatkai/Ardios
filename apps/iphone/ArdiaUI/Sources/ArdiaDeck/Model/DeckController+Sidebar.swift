import ArdiaShell

extension DeckController: SidebarActions {
  public var canReopenTab: Bool { source.snapshot.canReopen }

  public func closeTab(_ id: String) -> Bool {
    source.perform(.close(ids: [id]))
  }

  public func reopenTab(_ id: String, selecting selected: String?) -> Bool {
    source.reopenClosed(ids: [id], selecting: selected)
  }

  public func reopenLastClosed() {
    guard source.perform(.reopenLastClosed), let tab = deck.app.tabs.selectedId else { return }
    deck.app.selectTab(id: tab)
  }
}
