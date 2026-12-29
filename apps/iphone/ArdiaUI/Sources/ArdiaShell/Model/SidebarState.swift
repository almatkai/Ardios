import ArdiaDesign
import Observation
import SwiftUI

@Observable
public final class SidebarState {
  public private(set) var isOpen = false
  public private(set) var isHeld = false
  public var onRight = false
  public var fromBottom = true
  public var savedShare = SidebarMetrics.share
  public private(set) var pulledShare: CGFloat?
  public var stage: SidebarStage?
  @ObservationIgnored public var reduceMotion = false
  @ObservationIgnored public var saveShare: (CGFloat) -> Void = { _ in }
  private let motion: SpringAnimator

  public static let turn = SpringToken(response: 0.3, damping: 1)

  public init(now: @escaping () -> Double = { MediaClock.now() }) {
    motion = SpringAnimator(0, scale: 0.0003 / SpringValue.restDistance, now: now)
  }

  public var share: CGFloat { min(max(CGFloat(motion.value), 0), 1) }

  public var isShown: Bool { isOpen || share > 0 }

  public var isAtRest: Bool { !isHeld && !motion.isAnimating }

  public var width: CGFloat { pulledShare ?? savedShare }

  public func open() {
    guard !isOpen else { return }
    isOpen = true
    settle(velocity: 0)
  }

  public func close(velocity: CGFloat = 0) {
    guard isOpen else { return }
    isOpen = false
    settle(velocity: velocity)
  }

  public func closeAtOnce() {
    isOpen = false
    isHeld = false
    motion.set(0)
  }

  public func grab() {
    guard isOpen else { return }
    isHeld = true
    motion.stop()
  }

  public func pull(outward distance: CGFloat) {
    guard isHeld, let stage else { return }
    motion.set(Double(1 - max(distance, 0) / max(stage.pane, 1)))
  }

  public func letGo(outward distance: CGFloat, velocity: CGFloat) {
    guard isHeld else { return }
    isHeld = false
    let pane = stage?.pane ?? 1
    let shareVelocity = -velocity / max(pane, 1)
    if Fling.commits(translation: distance, velocity: velocity, distance: pane * 0.35) {
      close(velocity: shareVelocity)
    } else {
      settle(velocity: shareVelocity)
    }
  }

  public func resize(to share: CGFloat) {
    pulledShare = min(max(share, SidebarMetrics.shares.lowerBound), SidebarMetrics.shares.upperBound)
  }

  public func endResize() {
    guard let pulledShare else { return }
    let whole = (pulledShare * 100).rounded() / 100
    savedShare = whole
    self.pulledShare = nil
    saveShare(whole)
  }

  private func settle(velocity: CGFloat) {
    motion.land(to: isOpen ? 1 : 0, velocity: Double(velocity), token: Self.turn, reduceMotion: reduceMotion)
  }
}

public struct SidebarCardPose: ViewModifier {
  let screen: CGSize
  let corner: CGFloat
  @Environment(AppModel.self) private var model

  public init(screen: CGSize, corner: CGFloat) {
    self.screen = screen
    self.corner = corner
  }

  public func body(content: Content) -> some View {
    let share = model.sidebar.share
    let pose = share > 0 ? model.sidebar.stage?.pose(at: share, corner: corner) : nil
    content
      .overlay {
        Color.black
          .opacity(SidebarMetrics.veil * Double(pose == nil ? 0 : share))
          .allowsHitTesting(false)
      }
      .clipShape(SidebarCardWindow(window: pose?.window ?? CGRect(origin: .zero, size: screen), corner: pose?.corner ?? 0))
      .scaleEffect(pose?.scale ?? 1, anchor: .topLeading)
      .offset(pose?.offset ?? .zero)
  }
}

nonisolated struct SidebarCardWindow: Shape {
  let window: CGRect
  let corner: CGFloat

  func path(in rect: CGRect) -> Path {
    Path(roundedRect: window, cornerRadius: corner, style: .continuous)
  }
}

public struct SidebarFade: ViewModifier {
  @Environment(AppModel.self) private var model

  public init() {}

  public func body(content: Content) -> some View {
    content
      .opacity(Double(1 - min(model.sidebar.share * 3, 1)))
      .allowsHitTesting(!model.sidebar.isShown)
  }
}
