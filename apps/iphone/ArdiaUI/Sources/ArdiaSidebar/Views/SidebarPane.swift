#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI

struct SidebarPane: View {
  let context: SidebarContext
  let spaces: [SpaceEntry]
  let space: SpaceEntry?
  let fromBottom: Bool
  let height: CGFloat
  let width: CGFloat
  let newTabHeight: CGFloat
  let turn: (Int) -> Void
  let choose: (SpaceEntry) -> Void

  @State private var openTargeted = false
  @State private var pinnedTargeted = false

  private var line: SidebarLine { context.line }

  var body: some View {
    VStack(spacing: 0) {
      if fromBottom {
        openTabs
        divider
        pinnedTabs
        spaceCard.padding(.top, Spacing.tight)
      } else {
        spaceCard.padding(.bottom, Spacing.tight)
        pinnedTabs
        divider
        openTabs
      }
      NewTabCard(context: context, height: newTabHeight, look: space?.look ?? context.model.spaceLook)
        .padding(.top, SidebarMetrics.edge)
    }
  }

  private var openTabs: some View {
    ScrollViewReader { reader in
      ScrollView {
        LazyVStack(spacing: 0) {
          ForEach(line.cells) { cell in
            row(cell).id(cell.id)
          }
        }
        .animation(Motion.layout.animation, value: line.cells.map(\.id))
      }
      .defaultScrollAnchor(fromBottom ? .bottom : .top, for: .initialOffset)
      .defaultScrollAnchor(fromBottom ? .bottom : .top, for: .alignment)
      .scrollBounceBehavior(.basedOnSize)
      .scrollIndicators(.hidden)
      .onAppear { reveal(reader) }
    }
    .frame(maxHeight: .infinity)
    .background {
      RoundedRectangle(cornerRadius: SidebarMetrics.rowCorner, style: .continuous)
        .fill(SemanticColor.field.scheme.style)
        .opacity(openTargeted ? 1 : 0)
    }
    .modifier(SideDropZone(zone: .open, context: context, isTargeted: $openTargeted))
  }

  private func reveal(_ reader: ScrollViewProxy) {
    guard let selected = context.selectedID, let index = line.cells.firstIndex(where: { $0.id == "tab:" + selected }) else { return }
    if fromBottom, line.cells.count - index <= 6 { return }
    reader.scrollTo(line.cells[index].id, anchor: .center)
  }

  @ViewBuilder
  private var divider: some View {
    if !line.pins.pinned.isEmpty || pinnedTargeted { SideDivider() }
  }

  private var pinnedTabs: some View {
    let rows = CGFloat(line.pins.pinned.count) * SidebarMetrics.row
    let most = max(height * 0.24, height * 0.5 - SidebarMetrics.row * CGFloat(line.cells.count))
    let empty = line.pins.pinned.isEmpty
    return ScrollView {
      LazyVStack(spacing: 0) {
        ForEach(line.pins.pinned) { pin in PinnedRow(pin: pin, context: context, width: width) }
        if empty, pinnedTargeted {
          Label(SidebarCopy.pinTab, systemImage: "pin")
            .textRole(.supporting)
            .foregroundStyle(SemanticColor.supporting.scheme.style)
            .frame(maxWidth: .infinity, minHeight: SidebarMetrics.row)
        }
      }
      .animation(Motion.layout.animation, value: line.pins.pinned.map(\.key))
    }
    .scrollBounceBehavior(.basedOnSize)
    .scrollIndicators(.hidden)
    .frame(height: empty ? (pinnedTargeted ? SidebarMetrics.row : 0) : min(rows, most))
    .background {
      RoundedRectangle(cornerRadius: SidebarMetrics.rowCorner, style: .continuous)
        .fill(SemanticColor.field.scheme.style)
        .opacity(pinnedTargeted ? 1 : 0)
    }
    .modifier(SideDropZone(zone: .pinned, context: context, isTargeted: $pinnedTargeted))
  }

  private var spaceCard: some View {
    SpaceCard(context: context, spaces: spaces, space: space, isTargeted: pinnedTargeted && line.pins.pinned.isEmpty, turn: turn, choose: choose)
      .modifier(SideDropZone(zone: .pinned, context: context, isTargeted: $pinnedTargeted))
  }

  @ViewBuilder
  private func row(_ cell: SidebarCell) -> some View {
    switch cell {
    case .tab(let tab, let inGroup):
      OpenTabRow(tab: tab, inGroup: inGroup, context: context, width: width)
    case .group(let group):
      SideRow(title: group.name, note: "\(group.tabIDs.count)") {
        context.grouping?.setTabGroupCollapsed(id: group.id, collapsed: !group.isCollapsed)
      } icon: {
        Image(systemName: group.isCollapsed ? "folder.fill" : "chevron.down")
          .fixedFont(.init(size: 15, weight: .semibold))
          .foregroundStyle(SemanticColor.supporting.scheme.style)
      }
      .accessibilityHint(group.isCollapsed ? TabGroupCopy.expand : TabGroupCopy.collapse)
    }
  }
}

struct OpenTabRow: View {
  let tab: CoreTab
  let inGroup: Bool
  let context: SidebarContext
  let width: CGFloat

  var body: some View {
    let load = SidebarLoad.tab(tab)
    let canPin = SidebarLine.canPin(tab) && context.store != nil
    let lit = tab.id == context.selectedID
    SideSwipeRow(
      left: SwipeAct(title: SidebarCopy.close, symbol: "xmark", isDestructive: true) { context.board.closeWithUndo(tab, in: context.model, actions: context.actions) },
      right: canPin ? SwipeAct(title: SidebarCopy.pin, symbol: "pin.fill") { context.land(load, in: .pinned) } : nil
    ) {
      SideRow(
        title: context.title(of: tab), isLit: lit, isInGroup: inGroup,
        close: lit || width >= SidebarMetrics.markRoom ? { context.model.closeTab(id: tab.id) } : nil
      ) {
        context.board.select(tab, in: context.model)
      } icon: {
        if tab.isPrivate {
          IncognitoEyes(size: 16)
        } else {
          Favicon(image: nil, pageURL: tab.url, isPrivate: false, size: SidebarMetrics.icon)
        }
      }
      .contentShape(.contextMenuPreview, .rect(cornerRadius: SidebarMetrics.rowCorner, style: .continuous))
      .contextMenu {
        if canPin {
          PinMenuItems(load: load, context: context)
          Button(SidebarCopy.addBookmark, systemImage: "bookmark") { context.board.bookmark(tab, in: context.model) }
        }
        Button(SidebarCopy.rename, systemImage: "pencil") { context.board.naming = tab }
        Divider()
        Button(SidebarCopy.closeTab, systemImage: "xmark", role: .destructive) { context.board.closeWithUndo(tab, in: context.model, actions: context.actions) }
      }
      .modifier(SideDragSource(load: load, url: canPin ? tab.url : nil, board: context.board, core: context.model.core))
    }
  }
}

struct PinnedRow: View {
  let pin: SidePin
  let context: SidebarContext
  let width: CGFloat

  var body: some View {
    let load = SidebarLoad.pin(pin, from: .pinned)
    let tab = context.tab(for: pin)
    let lit = context.line.isLit(pin, selected: context.selectedID)
    SideSwipeRow(
      left: pin.link == nil ? nil : SwipeAct(title: SidebarCopy.unpin, symbol: "pin.slash.fill", isDestructive: true) { context.land(load, in: .open) },
      right: pin.link == nil ? nil : SwipeAct(title: SidebarCopy.favorite, symbol: "star.fill") { context.land(load, in: .favorites) }
    ) {
      face(lit: lit, tab: tab)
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
  }

  @ViewBuilder
  private func face(lit: Bool, tab: CoreTab?) -> some View {
    if let link = pin.link {
      SideRow(title: pin.title, isLit: lit, close: lit ? tab.map { tab in { context.model.closeTab(id: tab.id) } } : nil) {
        context.board.open(link, in: context.model)
      } icon: {
        SidePinIcon(pin: pin, size: SidebarMetrics.icon)
      }
    } else {
      FolderMenu(pin: pin, context: context) {
        HStack(spacing: Spacing.small) {
          SidePinIcon(pin: pin, size: SidebarMetrics.icon)
            .frame(width: SidebarMetrics.icon)
          Text(pin.title)
            .textRole(.supporting)
            .fontWeight(lit ? .semibold : .regular)
            .foregroundStyle(SemanticColor.text.scheme.style)
            .lineLimit(1)
            .frame(maxWidth: .infinity, alignment: .leading)
          Text("\(pin.links.count)")
            .textRole(.caption)
            .foregroundStyle(SemanticColor.supporting.scheme.style)
        }
        .padding(.horizontal, Spacing.small)
        .frame(height: SidebarMetrics.row)
        .contentShape(.rect)
      }
    }
  }
}

struct FolderMenu<Face: View>: View {
  let pin: SidePin
  let context: SidebarContext
  @ViewBuilder let face: Face

  var body: some View {
    Menu {
      ForEach(pin.links) { link in
        Button(link.title.isEmpty ? link.url : link.title) { context.board.open(link, in: context.model) }
      }
      Divider()
      Button(SidebarCopy.openAll, systemImage: "square.stack") { context.board.openAll(pin.links, in: context.model) }
    } label: {
      face
    }
    .menuOrder(.fixed)
    .buttonStyle(.ardiaRow)
    .accessibilityLabel(pin.title)
  }
}
#endif
