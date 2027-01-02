nonisolated public enum DefaultBrowserCopy {
  public static let title = "Make Ardios your default browser"
  public static let subtitle = "Open links from other apps in Ardios."
  public static let steps = ["Open Ardios in Settings", "Tap Default Browser App", "Select Ardios"]
  public static let action = "Open Ardios in Settings"
  public static let later = "Maybe Later"

  public static func numbered(_ steps: [String] = steps) -> [String] {
    steps.enumerated().map { index, step in "\(index + 1). \(step)" }
  }
}
