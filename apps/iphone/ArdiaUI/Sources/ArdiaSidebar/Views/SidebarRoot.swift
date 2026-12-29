#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI

public struct SidebarRoot: View {
  @Environment(AppModel.self) private var model
  @Environment(\.spaceDirectory) private var directory
  @Environment(\.sidePins) private var store
  @Environment(\.sidebarActions) private var actions
  @Environment(\.tabGrouping) private var grouping
  @Environment(\.colorScheme) private var scheme
  @Environment(\.accessibilityReduceMotion) private var reduceMotion
  @State private var board = SidebarBoard()
  @State private var name = ""

  public init() {}

  private var sidebar: SidebarState { model.sidebar }
  private var incognito: Bool { model.isIncognito }

  public var body: some View {
    GeometryReader { proxy in
      let safe = proxy.safeAreaInsets
      let screen = CGSize(width: proxy.size.width + safe.leading + safe.trailing, height: proxy.size.height + safe.top + safe.bottom)
      let stage = SidebarStage(
        screen: screen,
        safe: SidebarSafeArea(top: safe.top, bottom: safe.bottom, left: safe.leading, right: safe.trailing),
        onRight: sidebar.onRight,
        share: sidebar.width,
        favorites: incognito ? nil : store?.pins(in: directory?.currentSpaceID).favorites.count ?? 0
      )
      ZStack(alignment: .topLeading) {
        if sidebar.isShown { content(stage: stage, safe: safe) }
      }
      .frame(width: screen.width, height: screen.height, alignment: .topLeading)
      .ignoresSafeArea()
      .onChange(of: stage, initial: true) { _, stage in sidebar.stage = stage }
    }
    .ignoresSafeArea(.keyboard)
    .environment(\.layoutDirection, .leftToRight)
    .environment(\.colorScheme, incognito ? .dark : scheme)
    .onChange(of: reduceMotion, initial: true) { _, reduced in sidebar.reduceMotion = reduced }
    .onChange(of: sidebar.isOpen) { _, open in
      if open, let selected = model.selectedTab { model.isIncognito = selected.isPrivate }
    }
    .alert(SidebarCopy.renameTitle, isPresented: naming, presenting: board.naming) { tab in
      TextField(SidebarCopy.name, text: $name)
      Button(SidebarCopy.save) { model.tabNames.rename(tab, to: name) }
      Button(SidebarCopy.cancel, role: .cancel) {}
    }
    .onChange(of: board.naming) { _, tab in
      if let tab { name = model.tabNames.name(of: tab.id) ?? tab.title }
    }
    .hidesInAppSwitcher(whileShowingIncognito: incognito && sidebar.isShown)
  }

  private var naming: Binding<Bool> {
    Binding(get: { board.naming != nil }, set: { if !$0 { board.naming = nil } })
  }

  @ViewBuilder
  private func content(stage: SidebarStage, safe: EdgeInsets) -> some View {
    let share = sidebar.share
    let spaces = directory?.spaces ?? []
    let space = directory?.currentSpace
    let context = context(space: space)
    let near = stage.onRight ? safe.trailing : safe.leading
    let paneWidth = max(stage.pane - near - SidebarMetrics.edge * 2, 1)
    let look = space?.look ?? model.spaceLook
    ground(look: look)
    SidebarPane(
      context: context, spaces: spaces, space: space, fromBottom: sidebar.fromBottom,
      height: stage.screen.height - stage.trim, width: paneWidth, newTabHeight: SidebarShelf.actionsHeight(width: stage.shelf.width),
      turn: { step in turn(step, spaces: spaces, space: space) },
      choose: { entry in choose(entry, spaces: spaces, space: space) }
    )
    .id(incognito ? "incognito" : space?.id ?? "")
    .transition(turning)
    .frame(width: paneWidth)
    .padding(.top, max(safe.top, SidebarMetrics.edge))
    .padding(.bottom, max(safe.bottom, SidebarMetrics.edge))
    .padding(.horizontal, SidebarMetrics.edge)
    .padding(stage.onRight ? .trailing : .leading, near)
    .frame(width: stage.pane, height: stage.screen.height)
    .clipped()
    .offset(x: (stage.onRight ? stage.screen.width - stage.pane : 0) + stage.outward * (1 - share) * SidebarMetrics.parallax * stage.pane)
    .opacity(Double(min(0.3 + share, 1)))
    .accessibilityElement(children: .contain)
    .accessibilityLabel(SidebarCopy.tabs)
    cardGround(stage: stage, share: share)
    SidebarShelfView(context: context, width: stage.shelf.width, toggleIncognito: toggleIncognito)
      .frame(width: stage.shelf.width, height: stage.shelf.height)
      .offset(x: stage.shelf.minX, y: stage.shelf.minY + (1 - share) * stage.shelf.height * 0.5)
      .opacity(Double(share * share))
    SidebarGrip(stage: stage)
      .opacity(Double(share * share))
  }

  private func ground(look: SpaceLook) -> some View {
    let dark = scheme == .dark
    let stops = SpaceInk.windowTintStops(for: look, dark: dark)
    let colors = incognito ? [IncognitoColors.panel.color, IncognitoColors.panel.color] : [RGBA(stops.1).color, RGBA(stops.0).color]
    return LinearGradient(colors: colors, startPoint: .top, endPoint: .bottom)
      .animation(Motion.fade, value: look)
  }

  private func cardGround(stage: SidebarStage, share: CGFloat) -> some View {
    let pose = stage.pose(at: share, corner: SidebarMetrics.corner)
    return RoundedRectangle(cornerRadius: SidebarMetrics.corner, style: .continuous)
      .fill(ColorRoles.canvasSurface.style)
      .shadow(color: .black.opacity(0.22 * Double(share)), radius: SidebarMetrics.shadowRadius, y: 6)
      .frame(width: pose.frame.width, height: pose.frame.height)
      .contentShape(.rect)
      .gesture(closing(stage: stage))
      .offset(x: pose.frame.minX, y: pose.frame.minY)
      .accessibilityElement()
      .accessibilityLabel(SidebarCopy.hideSidebar)
      .accessibilityAddTraits(.isButton)
      .accessibilityAction { sidebar.close() }
  }

  private func closing(stage: SidebarStage) -> some Gesture {
    DragGesture(minimumDistance: 0, coordinateSpace: .global)
      .onChanged { value in
        guard sidebar.isOpen else { return }
        let distance = value.translation.width * stage.outward
        if !sidebar.isHeld {
          guard abs(value.translation.width) > Motion.pressSlop else { return }
          sidebar.grab()
        }
        sidebar.pull(outward: distance)
      }
      .onEnded { value in
        guard sidebar.isHeld else {
          if hypot(value.translation.width, value.translation.height) <= Motion.pressSlop { sidebar.close() }
          return
        }
        sidebar.letGo(outward: value.translation.width * stage.outward, velocity: value.velocity.width * stage.outward)
      }
  }

  private func context(space: SpaceEntry?) -> SidebarContext {
    let tabs = directory?.tabs(in: model.tabs, incognito: incognito) ?? model.tabs.tabs.filter { $0.isPrivate == incognito }
    let spaceID = directory?.currentSpaceID
    let pins = incognito ? SidePins.none : store?.pins(in: spaceID) ?? .none
    let ids = Set(tabs.map(\.id))
    var opened: [String: String] = [:]
    for link in pins.links {
      if let id = model.pinnedTab(for: link.pinnedLink), ids.contains(id), !opened.values.contains(id) { opened[link.key] = id }
    }
    let groups = grouping?.tabGroups(among: tabs.map(\.id)) ?? []
    return SidebarContext(
      board: board, model: model, store: store, actions: actions, grouping: grouping, spaceID: spaceID,
      line: SidebarLine(tabs: tabs, groups: groups, pins: pins, opened: opened), incognito: incognito)
  }

  private var turning: AnyTransition {
    guard !reduceMotion else { return .opacity }
    let forward = board.turnedForward
    return .asymmetric(
      insertion: .move(edge: forward ? .trailing : .leading).combined(with: .opacity),
      removal: .move(edge: forward ? .leading : .trailing).combined(with: .opacity)
    )
  }

  private func turn(_ step: Int, spaces: [SpaceEntry], space: SpaceEntry?) {
    guard let at = spaces.firstIndex(where: { $0.id == space?.id }), spaces.indices.contains(at + step) else { return }
    choose(spaces[at + step], spaces: spaces, space: space)
  }

  private func choose(_ entry: SpaceEntry, spaces: [SpaceEntry], space: SpaceEntry?) {
    let from = spaces.firstIndex { $0.id == space?.id } ?? 0
    let to = spaces.firstIndex { $0.id == entry.id } ?? 0
    board.turnedForward = to >= from
    model.haptics.play(.selection)
    withAnimation(Motion.handoff.animation(reduceMotion: reduceMotion)) { directory?.selectSpace(id: entry.id) }
  }

  private func toggleIncognito() {
    model.haptics.play(.selection)
    board.turnedForward = !incognito
    withAnimation(Motion.handoff.animation(reduceMotion: reduceMotion)) { model.isIncognito.toggle() }
  }
}

private struct SidebarGrip: View {
  let stage: SidebarStage
  @Environment(AppModel.self) private var model
  @State private var began: CGFloat?

  var body: some View {
    let x = stage.onRight ? stage.screen.width - stage.pane + SidebarMetrics.edge / 2 : stage.pane - SidebarMetrics.edge / 2
    Capsule()
      .fill(SemanticColor.supporting.scheme.style)
      .opacity(began == nil ? 0.45 : 0.9)
      .frame(width: SidebarMetrics.gripWidth, height: SidebarMetrics.gripHeight)
      .frame(width: SidebarMetrics.gripTouch, height: SidebarMetrics.gripHeight + Spacing.section)
      .contentShape(.rect)
      .highPriorityGesture(resizing)
      .position(x: x, y: stage.card.midY)
      .accessibilityElement()
      .accessibilityLabel(SidebarCopy.sidebarWidth)
      .accessibilityValue(Text(Double(model.sidebar.width).formatted(.percent.precision(.fractionLength(0)))))
      .accessibilityAdjustableAction { direction in
        model.sidebar.resize(to: model.sidebar.width + (direction == .increment ? 0.05 : -0.05))
        model.sidebar.endResize()
      }
  }

  private var resizing: some Gesture {
    DragGesture(minimumDistance: 2, coordinateSpace: .global)
      .onChanged { value in
        let start = began ?? model.sidebar.width
        if began == nil {
          began = start
          model.haptics.play(.selection)
        }
        model.sidebar.resize(to: start - stage.outward * value.translation.width / max(stage.screen.width, 1))
      }
      .onEnded { _ in
        began = nil
        model.sidebar.endResize()
      }
  }
}
#endif
