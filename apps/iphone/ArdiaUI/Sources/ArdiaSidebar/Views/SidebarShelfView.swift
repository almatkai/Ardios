#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI

struct SidebarShelfView: View {
  let context: SidebarContext
  let width: CGFloat
  let toggleIncognito: () -> Void

  @State private var isTargeted = false

  var body: some View {
    VStack(spacing: SidebarMetrics.edge) {
      if !context.incognito { favorites }
      actions
    }
  }

  private var favorites: some View {
    let pins = context.line.pins.favorites
    let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
    let columns = Array(repeating: GridItem(.flexible(), spacing: SidebarShelf.gap), count: SidebarShelf.columns(width: width))
    return Group {
      if pins.isEmpty {
        Label(SidebarCopy.dragFavorites, systemImage: "star")
          .textRole(.caption)
          .foregroundStyle(SemanticColor.supporting.scheme.style)
          .multilineTextAlignment(.leading)
          .padding(.horizontal, Spacing.small)
          .frame(maxWidth: .infinity, maxHeight: .infinity)
      } else {
        ScrollView {
          LazyVGrid(columns: columns, spacing: SidebarShelf.gap) {
            ForEach(pins) { pin in FavoriteTile(pin: pin, context: context) }
          }
          .padding(SidebarShelf.pad)
          .animation(Motion.layout.animation, value: pins.map(\.key))
        }
        .scrollBounceBehavior(.basedOnSize)
        .scrollIndicators(.hidden)
      }
    }
    .frame(maxHeight: .infinity)
    .background { shape.fill(isTargeted ? SemanticColor.pressed.scheme.style : SemanticColor.field.scheme.style) }
    .clipShape(shape)
    .overlay { shape.strokeBorder(isTargeted ? SemanticColor.accent.scheme.style : SemanticColor.border.scheme.style, lineWidth: isTargeted ? 2 : 0.5) }
    .contentShape(shape)
    .modifier(SideDropZone(zone: .favorites, context: context, isTargeted: $isTargeted))
  }

  private var actions: some View {
    let columns = Array(repeating: GridItem(.flexible(), spacing: SidebarShelf.gap), count: SidebarShelf.actions / SidebarShelf.actionLines(width: width))
    return LazyVGrid(columns: columns, spacing: SidebarShelf.gap) {
      ShelfButton(title: SidebarCopy.incognito, isLit: context.incognito, action: toggleIncognito) {
        IncognitoEyes(isOpen: context.incognito, size: 18)
      }
      .accessibilityAddTraits(context.incognito ? [.isToggle, .isSelected] : .isToggle)
      ShelfButton(title: SidebarCopy.library, symbol: "clock.arrow.circlepath") { context.board.present(.library(.history), in: context.model) }
      ShelfButton(title: SidebarCopy.downloads, symbol: "arrow.down.circle") { context.board.present(.library(.downloads), in: context.model) }
      ShelfButton(title: SidebarCopy.settings, symbol: "gearshape") { context.board.present(.settings(page: nil), in: context.model) }
    }
  }
}

struct FavoriteTile: View {
  let pin: SidePin
  let context: SidebarContext

  var body: some View {
    let load = SidebarLoad.pin(pin, from: .favorites)
    let lit = context.line.isLit(pin, selected: context.selectedID)
    let tab = context.tab(for: pin)
    Group {
      if let link = pin.link {
        Button { context.board.open(link, in: context.model) } label: { face(lit: lit, isOpen: tab != nil) }
          .buttonStyle(.ardiaFilled)
          .accessibilityLabel(pin.title)
      } else {
        FolderMenu(pin: pin, context: context) { face(lit: lit, isOpen: false) }
      }
    }
    .contentShape(.contextMenuPreview, .rect(cornerRadius: SidebarMetrics.rowCorner, style: .continuous))
    .contextMenu {
      PinMenuItems(load: load, context: context)
      if let tab {
        Divider()
        Button(SidebarCopy.closeTab, systemImage: "xmark", role: .destructive) { context.model.closeTab(id: tab.id) }
      }
    }
    .modifier(SideDragSource(load: load, url: pin.link?.url, board: context.board, core: context.model.core))
  }

  private func face(lit: Bool, isOpen: Bool) -> some View {
    let shape = RoundedRectangle(cornerRadius: SidebarMetrics.rowCorner, style: .continuous)
    return Group {
      if pin.link == nil { FolderFace(links: pin.links) } else { SidePinIcon(pin: pin, size: 26) }
    }
      .frame(maxWidth: .infinity, minHeight: SidebarShelf.tile, maxHeight: SidebarShelf.tile)
      .background { shape.fill(lit ? SemanticColor.pressed.scheme.style : SemanticColor.rest.scheme.style) }
      .overlay(alignment: .bottom) {
        if isOpen {
          Circle()
            .fill(SemanticColor.supporting.scheme.style)
            .frame(width: 4, height: 4)
            .padding(.bottom, 4)
        }
      }
      .contentShape(shape)
  }
}

private struct FolderFace: View {
  let links: [SideLink]

  var body: some View {
    let shape = RoundedRectangle(cornerRadius: SidebarShelf.folderCorner, style: .continuous)
    let icon = GridItem(.fixed(SidebarShelf.folderIcon), spacing: SidebarShelf.folderGap)
    let side = SidebarShelf.folderIcon * 2 + SidebarShelf.folderGap * 3
    LazyVGrid(columns: [icon, icon], alignment: .leading, spacing: SidebarShelf.folderGap) {
      ForEach(links.prefix(4)) { link in
        Favicon(image: nil, pageURL: link.url, isPrivate: false, size: SidebarShelf.folderIcon)
      }
    }
    .padding(SidebarShelf.folderGap)
    .frame(width: side, height: side, alignment: .topLeading)
    .background { shape.fill(SemanticColor.pressed.scheme.style) }
    .overlay { shape.strokeBorder(SemanticColor.border.scheme.style, lineWidth: 0.5) }
    .accessibilityHidden(true)
  }
}

private struct ShelfButton<Icon: View>: View {
  let title: String
  var isLit = false
  let action: () -> Void
  @ViewBuilder let icon: Icon

  var body: some View {
    let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
    Button(action: action) {
      icon
        .foregroundStyle(SemanticColor.text.scheme.style)
        .frame(maxWidth: .infinity, minHeight: SidebarShelf.action, maxHeight: SidebarShelf.action)
        .background { shape.fill(isLit ? SemanticColor.pressed.scheme.style : SemanticColor.field.scheme.style) }
        .overlay { shape.strokeBorder(SemanticColor.border.scheme.style, lineWidth: 0.5) }
        .contentShape(shape)
    }
    .buttonStyle(.ardiaFilled)
    .accessibilityLabel(title)
    .accessibilityShowsLargeContentViewer { Text(title) }
  }
}

private struct ShelfGlyph: View {
  let symbol: String

  var body: some View {
    Image(systemName: symbol).fixedFont(.init(size: 18, weight: .medium))
  }
}

private extension ShelfButton where Icon == ShelfGlyph {
  init(title: String, symbol: String, action: @escaping () -> Void) {
    self.init(title: title, action: action) { ShelfGlyph(symbol: symbol) }
  }
}
#endif
