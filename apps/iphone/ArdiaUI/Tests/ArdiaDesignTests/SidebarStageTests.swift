import ArdiaDesign
import CoreGraphics
import Testing

struct SidebarStageTests {
  private let screen = CGSize(width: 402, height: 874)
  private let safe = SidebarSafeArea(top: 62, bottom: 34)

  @Test func `the page card starts as the whole screen and rests beside the pane`() {
    let stage = SidebarStage(screen: screen, safe: safe, onRight: false, favorites: 4)
    let start = stage.pose(at: 0, corner: 0)
    #expect(start.frame == CGRect(origin: .zero, size: screen))
    #expect(start.scale == 1 && start.offset == .zero)
    let end = stage.pose(at: 1, corner: 0)
    #expect(end.frame == stage.card)
    #expect(stage.card.minX == stage.pane)
    #expect(stage.card.maxX == screen.width - SidebarMetrics.edge)
    #expect(stage.card.maxY + SidebarMetrics.edge == stage.shelf.minY)
    #expect(stage.shelf.maxY == screen.height - safe.bottom)
  }

  @Test func `the right side mirrors the left one`() {
    let left = SidebarStage(screen: screen, safe: safe, onRight: false, favorites: 4)
    let right = SidebarStage(screen: screen, safe: safe, onRight: true, favorites: 4)
    #expect(abs(right.card.minX - (screen.width - left.card.maxX)) < 0.001)
    #expect(right.card.size == left.card.size)
    #expect(left.outward == -right.outward)
  }

  @Test func `the scaled page always covers its window`() {
    for share in [0.34, 0.52, 0.68] {
      let stage = SidebarStage(screen: screen, safe: safe, onRight: false, share: share, favorites: 0)
      for step in 0...10 {
        let pose = stage.pose(at: CGFloat(step) / 10, corner: 0)
        #expect(pose.window.width <= screen.width + 0.01)
        #expect(pose.window.maxY <= screen.height + 0.01)
      }
    }
  }

  @Test func `favourites take two lines at most, one on a short screen`() {
    #expect(SidebarShelf.lines(count: 0, width: 180, tall: 874) == 1)
    #expect(SidebarShelf.lines(count: 30, width: 180, tall: 874) == 2)
    #expect(SidebarShelf.lines(count: 30, width: 180, tall: 400) == 1)
    #expect(SidebarShelf.actionLines(width: 120) == 2)
    #expect(SidebarShelf.actionLines(width: 190) == 1)
  }
}

struct SidebarShelfHeightTests {
  @Test func `new tab is as tall as the buttons beside it`() {
    let one = SidebarShelf.actionsHeight(width: 400)
    let two = SidebarShelf.actionsHeight(width: 120)
    #expect(SidebarShelf.actionLines(width: 400) == 1 && SidebarShelf.actionLines(width: 120) == 2)
    #expect(one == SidebarShelf.action)
    #expect(two == SidebarShelf.action * 2 + SidebarShelf.gap)
  }
}
