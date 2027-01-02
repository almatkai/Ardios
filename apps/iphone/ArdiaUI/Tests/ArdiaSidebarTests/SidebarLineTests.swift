import ArdiaDesign
import ArdiaShell
import CoreGraphics
import Testing

@testable import ArdiaSidebar

struct SidebarLineTests {
  private func tab(_ id: String, url: String = "https://example.com/", isPrivate: Bool = false) -> CoreTab {
    CoreTab(id: id, url: url, title: id, isPrivate: isPrivate, lastActiveMs: 0)
  }

  private func pin(_ key: String) -> SidePin {
    SidePin(link: SideLink(key: key, title: key, url: "https://\(key).com/"))
  }

  @Test func `a tab opened from a pin shows only on its pin`() {
    let line = SidebarLine(tabs: [tab("a"), tab("b")], groups: [], pins: SidePins(pinned: [pin("p")]), opened: ["p": "b"])
    #expect(line.cells.map(\.id) == ["tab:a"])
    #expect(line.tabCount == 1)
    #expect(line.isLit(pin("p"), selected: "b"))
    #expect(!line.isLit(pin("p"), selected: "a"))
  }

  @Test func `tabs keep their order so the newest stays last`() {
    let line = SidebarLine(tabs: [tab("old"), tab("mid"), tab("new")], groups: [], pins: .none, opened: [:])
    #expect(line.cells.map(\.id) == ["tab:old", "tab:mid", "tab:new"])
  }

  @Test func `only ordinary web pages can be pinned`() {
    #expect(SidebarLine.canPin(tab("a")))
    #expect(!SidebarLine.canPin(tab("a", isPrivate: true)))
    #expect(!SidebarLine.canPin(tab("a", url: "")))
    #expect(!SidebarLine.canPin(tab("a", url: "ardia://settings")))
  }

  @Test func `a load lands anywhere but where it came from, and folders stay put`() {
    let open = SidebarLoad.tab(tab("a"))
    #expect(open.lands(in: .pinned) && open.lands(in: .favorites) && !open.lands(in: .open))
    let pinned = SidebarLoad.pin(pin("p"), from: .pinned)
    #expect(pinned.lands(in: .open) && pinned.lands(in: .favorites) && !pinned.lands(in: .pinned))
    let folder = SidebarLoad.pin(SidePin(key: "f", title: "f", kind: .folder([])), from: .pinned)
    #expect(!folder.lands(in: .open) && !folder.lands(in: .favorites))
  }

  @Test func `a swipe acts past half the row and only where it has an action`() {
    #expect(SwipeRule.isArmed(-120, width: 200, leading: true, trailing: false))
    #expect(!SwipeRule.isArmed(-90, width: 200, leading: true, trailing: false))
    #expect(!SwipeRule.isArmed(120, width: 200, leading: true, trailing: false))
    #expect(!SwipeRule.isArmed(-120, width: 0, leading: true, trailing: true))
    #expect(SwipeRule.shown(-50, leading: true, trailing: false) == -50)
    #expect(SwipeRule.shown(50, leading: true, trailing: false) == 50 * SwipeRule.stiff)
  }

  @Test func `swiping the space card left turns to the next space`() {
    #expect(SpaceTurn.step(-80, velocity: 0) == 1)
    #expect(SpaceTurn.step(80, velocity: 0) == -1)
    #expect(SpaceTurn.step(-8, velocity: 0) == 0)
  }

  @Test func `demo pins move between the zones and leave`() async {
    let store = SidebarDemo.pins(shown: true)
    #expect(await store.move("pin-figma", to: .favorites, in: nil))
    #expect(store.pins(in: nil).pinned.map(\.key) == ["pin-linear"])
    #expect(store.pins(in: nil).favorites.last?.key == "pin-figma")
    #expect(await store.unpin("pin-figma", in: nil))
    #expect(!store.pins(in: nil).links.contains { $0.key == "pin-figma" })
  }
}
