import CoreGraphics

nonisolated public enum SidebarMetrics {
  public static let widest: CGFloat = 320
  public static let corner: CGFloat = Radius.panel
  public static let edge: CGFloat = 12
  public static let share: CGFloat = 0.52
  public static let shares: ClosedRange<CGFloat> = 0.34...0.68
  public static let parallax: CGFloat = 0.28
  public static let veil: Double = 0.08
  public static let shadowRadius: CGFloat = 24
  public static let gripWidth: CGFloat = 5
  public static let gripHeight: CGFloat = 64
  public static let gripTouch: CGFloat = 28
  public static let row: CGFloat = 46
  public static let rowCorner: CGFloat = 13
  public static let icon: CGFloat = 22
  public static let spaceCard: CGFloat = 2 * SidebarShelf.pad + SidebarShelf.tile
  public static let profileMark: CGFloat = 24
  public static let profileBadge: CGFloat = 44
  public static let markRoom: CGFloat = 170
  public static let closeRoom: CGFloat = 150
  public static let short: CGFloat = 560
}

nonisolated public enum SidebarShelf {
  public static let tile: CGFloat = 54
  public static let pad: CGFloat = 10
  public static let gap: CGFloat = 8
  public static let action: CGFloat = 52
  public static let actions = 4
  public static let folderIcon: CGFloat = 14
  public static let folderGap: CGFloat = 4
  public static let folderCorner: CGFloat = 11
  static let leastAction: CGFloat = 40
  static let mostColumns = 5
  static let mostLines = 2

  public static func columns(width: CGFloat) -> Int {
    min(max(Int((width - 2 * pad + gap) / (tile + gap)), 2), mostColumns)
  }

  public static func lines(count: Int, width: CGFloat, tall: CGFloat) -> Int {
    guard tall >= SidebarMetrics.short else { return 1 }
    let columns = columns(width: width)
    return min(max((count + columns - 1) / columns, 1), mostLines)
  }

  public static func actionLines(width: CGFloat) -> Int {
    width >= CGFloat(actions) * leastAction + CGFloat(actions - 1) * gap ? 1 : 2
  }

  public static func actionsHeight(width: CGFloat) -> CGFloat {
    let lines = actionLines(width: width)
    return CGFloat(lines) * action + CGFloat(lines - 1) * gap
  }

  public static func height(favorites: Int?, width: CGFloat, tall: CGFloat) -> CGFloat {
    let below = actionsHeight(width: width)
    guard let favorites else { return below }
    let lines = lines(count: favorites, width: width, tall: tall)
    return 2 * pad + CGFloat(lines) * tile + CGFloat(lines - 1) * gap + SidebarMetrics.edge + below
  }
}

nonisolated public struct SidebarSafeArea: Hashable, Sendable {
  public var top: CGFloat
  public var bottom: CGFloat
  public var left: CGFloat
  public var right: CGFloat

  public init(top: CGFloat = 0, bottom: CGFloat = 0, left: CGFloat = 0, right: CGFloat = 0) {
    self.top = top
    self.bottom = bottom
    self.left = left
    self.right = right
  }
}

nonisolated public struct SidebarStage: Hashable, Sendable {
  public let screen: CGSize
  public let pane: CGFloat
  public let card: CGRect
  public let shelf: CGRect
  public let trim: CGFloat
  public let onRight: Bool

  public init(screen: CGSize, safe: SidebarSafeArea, onRight: Bool, share: CGFloat = SidebarMetrics.share, favorites: Int?) {
    let near = onRight ? safe.right : safe.left
    let far = onRight ? safe.left : safe.right
    let edge = SidebarMetrics.edge
    let pane = min(screen.width * share, SidebarMetrics.widest + near)
    let width = max(screen.width - far - edge - pane, 1)
    let foot = screen.height - max(safe.bottom, edge)
    let shelfHeight = SidebarShelf.height(favorites: favorites, width: width, tall: screen.height)
    let left = onRight ? far + edge : pane
    let top = max(safe.top, edge)
    self.screen = screen
    self.pane = pane
    self.onRight = onRight
    trim = safe.top
    shelf = CGRect(x: left, y: foot - shelfHeight, width: width, height: shelfHeight)
    card = CGRect(x: left, y: top, width: width, height: max(foot - shelfHeight - edge - top, 1))
  }

  public var outward: CGFloat { onRight ? 1 : -1 }

  public func pose(at share: CGFloat, corner: CGFloat) -> SidebarPose {
    let share = min(max(share, 0), 1)
    let frame = CGRect(
      x: card.minX * share,
      y: card.minY * share,
      width: screen.width + (card.width - screen.width) * share,
      height: screen.height + (card.height - screen.height) * share
    )
    let trim = trim * share
    let scale = max(frame.width / max(screen.width, 1), frame.height / max(screen.height - trim, 1))
    return SidebarPose(
      scale: scale,
      frame: frame,
      window: CGRect(x: 0, y: trim, width: frame.width / scale, height: frame.height / scale),
      corner: (corner + (SidebarMetrics.corner - corner) * share) / scale
    )
  }
}

nonisolated public struct SidebarPose: Hashable, Sendable {
  public let scale: CGFloat
  public let frame: CGRect
  public let window: CGRect
  public let corner: CGFloat

  public var offset: CGSize { CGSize(width: frame.minX, height: frame.minY - window.minY * scale) }
}
