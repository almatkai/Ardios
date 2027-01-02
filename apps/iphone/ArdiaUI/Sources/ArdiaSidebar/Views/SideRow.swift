#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI

struct SideRow<Icon: View>: View {
  let title: String
  var isLit = false
  var isInGroup = false
  var note: String?
  var close: (() -> Void)?
  let open: () -> Void
  @ViewBuilder let icon: Icon

  var body: some View {
    HStack(spacing: 0) {
      Button(action: open) {
        HStack(spacing: Spacing.small) {
          icon.frame(width: SidebarMetrics.icon, height: SidebarMetrics.icon)
          Text(title)
            .textRole(.supporting)
            .fontWeight(isLit ? .semibold : .regular)
            .foregroundStyle(SemanticColor.text.scheme.style)
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
          if let note {
            Text(note)
              .textRole(.caption)
              .foregroundStyle(SemanticColor.supporting.scheme.style)
          }
        }
        .padding(.leading, isInGroup ? Spacing.large : Spacing.small)
        .padding(.trailing, close == nil ? Spacing.small : 0)
        .frame(height: SidebarMetrics.row)
        .contentShape(.rect)
      }
      .buttonStyle(.ardiaRow)
      .accessibilityLabel(title)
      .accessibilityAddTraits(isLit ? .isSelected : [])
      if let close {
        Button(SidebarCopy.closeTab, systemImage: "xmark", action: close)
          .labelStyle(.iconOnly)
          .fixedFont(.init(size: 12, weight: .semibold))
          .foregroundStyle(SemanticColor.supporting.scheme.style)
          .frame(width: 38, height: SidebarMetrics.row)
          .contentShape(.rect)
          .buttonStyle(.ardiaGlyphOnGlass)
      }
    }
    .containerShape(.rect(cornerRadius: SidebarMetrics.rowCorner, style: .continuous))
    .background {
      if isLit {
        RoundedRectangle(cornerRadius: SidebarMetrics.rowCorner, style: .continuous)
          .fill(SemanticColor.rest.scheme.style)
      }
    }
  }
}

struct SidePinIcon: View {
  let pin: SidePin
  let size: CGFloat

  var body: some View {
    if let link = pin.link {
      Favicon(image: nil, pageURL: link.url, isPrivate: false, size: size)
    } else if let emoji = pin.emoji {
      Text(emoji).fixedFont(.init(size: size * 0.86, weight: .regular))
    } else {
      Image(systemName: pin.symbol ?? "folder.fill")
        .fixedFont(.init(size: size * 0.8, weight: .medium))
        .foregroundStyle(SemanticColor.supporting.scheme.style)
    }
  }
}

struct SideDivider: View {
  var body: some View {
    Line()
      .stroke(SemanticColor.border.scheme.style, style: StrokeStyle(lineWidth: 1, dash: [4, 4]))
      .frame(height: 1)
      .padding(.vertical, Spacing.tight)
      .padding(.horizontal, Spacing.tight)
      .accessibilityHidden(true)
  }

  private struct Line: Shape {
    func path(in rect: CGRect) -> Path {
      Path { path in
        path.move(to: CGPoint(x: rect.minX, y: rect.midY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
      }
    }
  }
}
#endif
