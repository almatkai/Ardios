import CoreGraphics
import ArdiaDesign

nonisolated enum SwipeRule {
  static let commits: CGFloat = 0.5
  static let stiff: CGFloat = 0.18

  static func shown(_ raw: CGFloat, leading: Bool, trailing: Bool) -> CGFloat {
    allowed(raw, leading: leading, trailing: trailing) ? raw : raw * stiff
  }

  static func isArmed(_ raw: CGFloat, width: CGFloat, leading: Bool, trailing: Bool) -> Bool {
    width > 0 && allowed(raw, leading: leading, trailing: trailing) && abs(raw) > width * commits
  }

  private static func allowed(_ raw: CGFloat, leading: Bool, trailing: Bool) -> Bool {
    raw < 0 && leading || raw > 0 && trailing
  }
}

nonisolated enum SpaceTurn {
  static let distance: CGFloat = 36

  static func step(_ translation: CGFloat, velocity: CGFloat) -> Int {
    let projected = Fling.projected(translation, velocity: velocity)
    guard abs(projected) >= distance, projected * translation > 0 else { return 0 }
    return translation < 0 ? 1 : -1
  }
}
