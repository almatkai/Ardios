import ArdiaDesign
import ArdiaTestSupport
import CoreGraphics
import Foundation
import Testing

@testable import ArdiaShell

struct SidebarStateTests {
  @Test func `resizing stays in range, saves a whole percent once and survives`() {
    let sidebar = SidebarState()
    var saved: [CGFloat] = []
    sidebar.saveShare = { saved.append($0) }
    sidebar.resize(to: 0.9)
    #expect(sidebar.width == SidebarMetrics.shares.upperBound)
    sidebar.resize(to: 0.4567)
    sidebar.endResize()
    sidebar.endResize()
    #expect(saved == [0.46])
    #expect(sidebar.width == 0.46)
  }

  @Test func `closing at once leaves nothing on screen`() {
    let sidebar = SidebarState()
    sidebar.reduceMotion = true
    sidebar.open()
    #expect(sidebar.isOpen && sidebar.isShown)
    sidebar.closeAtOnce()
    #expect(!sidebar.isShown && sidebar.share == 0)
  }

  @Test func `phone pins stay in their space, move without doubling and come back`() async throws {
    let defaults = ScratchDefaults()
    var next = 0
    let pins = PhonePins(defaults: defaults) { next += 1; return "\(next)" }
    let key = try #require(await pins.pin(url: "https://a.com/", title: "A", at: .pinned, in: "work"))
    #expect(PhonePins.holds(key))
    #expect(await pins.pin(url: "https://a.com/", title: "A", at: .favorites, in: "work") == key)
    #expect(pins.pins(in: "work").pinned.isEmpty)
    #expect(pins.pins(in: "work").favorites.map(\.key) == [key])
    #expect(pins.pins(in: nil) == .none)
    #expect(PhonePins(defaults: defaults).pins(in: "work").favorites.map(\.key) == [key])
    #expect(await pins.unpin(key, in: "work"))
    #expect(pins.pins(in: "work") == .none)
  }

  @Test func `tab names last with their tab, and private ones never reach the disk`() throws {
    let defaults = ScratchDefaults()
    let names = TabNames(defaults: defaults)
    let open = CoreTab(id: "a", url: "https://a.com/", title: "A", isPrivate: false, lastActiveMs: 0)
    let hidden = CoreTab(id: "b", url: "https://b.com/", title: "B", isPrivate: true, lastActiveMs: 0)
    names.rename(open, to: "  Mine ")
    names.rename(hidden, to: "Secret")
    #expect(names.name(of: "a") == "Mine" && names.name(of: "b") == "Secret")
    let again = TabNames(defaults: defaults)
    #expect(again.name(of: "a") == "Mine" && again.name(of: "b") == nil)
    names.forgetPrivate()
    #expect(names.name(of: "b") == nil)
    names.keep(only: [])
    #expect(TabNames(defaults: defaults).name(of: "a") == nil)
  }
}
