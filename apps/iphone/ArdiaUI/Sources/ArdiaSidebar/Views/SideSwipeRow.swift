#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI

struct SwipeAct {
  let title: String
  let symbol: String
  var isDestructive = false
  let run: () -> Void
}

struct SideSwipeRow<Content: View>: View {
  let left: SwipeAct?
  let right: SwipeAct?
  @ViewBuilder let content: Content

  @Environment(\.haptics) private var haptics
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @Environment(\.colorScheme) private var scheme
  @State private var offset: CGFloat = 0
  @State private var width: CGFloat = 0
  @State private var armed = false

  var body: some View {
    let act = offset < 0 ? left : right
    content
      .offset(x: offset)
      .background {
        if let act, offset != 0 { ground(act) }
      }
      .clipShape(.rect(cornerRadius: SidebarMetrics.rowCorner, style: .continuous))
      .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
      .gesture(SidePan(isEnabled: left != nil || right != nil, onEvent: handle))
      .accessibilityActions {
        ForEach([left, right].compactMap(\.self), id: \.title) { act in
          Button(act.title, action: act.run)
        }
      }
  }

  private func ground(_ act: SwipeAct) -> some View {
    let fill = act.isDestructive ? SemanticColor.destructive.scheme : SemanticColor.accent.scheme
    let toRight = offset > 0
    let shown = min(abs(offset) / 64, 1)
    return HStack(spacing: Spacing.hairline) {
      Image(systemName: act.symbol)
      Text(act.title).lineLimit(1).fixedSize()
    }
    .textRole(.caption)
    .fontWeight(.semibold)
    .foregroundStyle(SemanticPalette.onAccent.style)
    .scaleEffect(armed ? 1.06 : 1)
    .animation(Motion.snap.animation(reduceMotion: reduceMotion), value: armed)
    .opacity(Double(shown * shown))
    .padding(.horizontal, Spacing.small)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: toRight ? .leading : .trailing)
    .background(alignment: toRight ? .leading : .trailing) {
      RoundedRectangle(cornerRadius: SidebarMetrics.rowCorner, style: .continuous)
        .fill(fill.style)
        .frame(width: max(abs(offset) - Spacing.hairline, 0))
    }
    .accessibilityHidden(true)
  }

  private func handle(_ event: SidePanEvent) {
    switch event {
    case .changed(let raw):
      offset = SwipeRule.shown(raw, leading: left != nil, trailing: right != nil)
      let now = SwipeRule.isArmed(raw, width: width, leading: left != nil, trailing: right != nil)
      if now != armed {
        armed = now
        haptics?.play(.selection)
      }
    case .ended:
      finish()
    case .cancelled:
      armed = false
      settle()
    }
  }

  private func finish() {
    guard armed, let act = offset < 0 ? left : right else { return settle() }
    armed = false
    withAnimation(Motion.snap.animation(reduceMotion: reduceMotion)) {
      offset = offset < 0 ? -width : width
    } completion: {
      act.run()
      Task {
        try? await Task.sleep(for: .milliseconds(400))
        offset = 0
      }
    }
  }

  private func settle() {
    withAnimation(Motion.layout.animation(reduceMotion: reduceMotion)) { offset = 0 }
  }
}
#endif
