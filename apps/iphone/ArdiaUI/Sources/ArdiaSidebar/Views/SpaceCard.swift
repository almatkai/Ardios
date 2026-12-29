#if os(iOS)
import ArdiaDesign
import ArdiaShell
import SwiftUI

struct SpaceCard: View {
  let context: SidebarContext
  let spaces: [SpaceEntry]
  let space: SpaceEntry?
  let isTargeted: Bool
  let turn: (Int) -> Void
  let choose: (SpaceEntry) -> Void

  @Environment(\.colorScheme) private var scheme
  @Environment(\.profileDirectory) private var profiles

  private var switcher: (any ProfileDirectory)? { context.incognito ? nil : profiles }
  private var showsMenu: Bool { !context.incognito && (spaces.count > 1 || context.model.isSyncEnabled()) }

  var body: some View {
    Group {
      if showsMenu {
        Menu { choices } label: { face }
          .menuOrder(.fixed)
          .buttonStyle(.ardiaFilled)
          .accessibilityHint(SidebarCopy.spaces)
      } else {
        face
      }
    }
    .gesture(SidePan(isEnabled: spaces.count > 1 && !context.incognito) { event in
      if case .ended(let x, let velocity) = event {
        let step = SpaceTurn.step(x, velocity: velocity)
        if step != 0 { turn(step) }
      }
    })
    .accessibilityElement(children: .combine)
    .accessibilityValue(context.line.holds)
    .overlay(alignment: .topTrailing) {
      if let switcher { ProfileSwitch(directory: switcher, haptics: context.model.haptics) }
    }
  }

  @ViewBuilder
  private var choices: some View {
    ForEach(spaces) { entry in
      Button {
        if entry.id != space?.id { choose(entry) }
      } label: {
        if entry.id == space?.id {
          Label(entry.name, systemImage: "checkmark")
        } else if let symbol = entry.symbol {
          Label(entry.name, systemImage: symbol)
        } else {
          Text(entry.emoji.map { $0 + " " + entry.name } ?? entry.name)
        }
      }
    }
    if context.model.isSyncEnabled() {
      Divider()
      Button(SidebarCopy.spaces, systemImage: "laptopcomputer") { context.board.present(.spaces, in: context.model) }
    }
  }

  private var face: some View {
    let shape = RoundedRectangle(cornerRadius: Radius.card, style: .continuous)
    return VStack(alignment: .leading, spacing: Spacing.tight) {
      HStack(spacing: Spacing.tight) {
        ViewThatFits(in: .horizontal) {
          HStack(spacing: Spacing.tight) {
            mark
            name.fixedSize()
          }
          name.lineLimit(1)
        }
        Spacer(minLength: switcher == nil ? 0 : SidebarMetrics.profileBadge)
      }
      if !context.incognito, (2...9).contains(spaces.count) {
        HStack(spacing: 5) {
          ForEach(spaces) { entry in
            let here = entry.id == space?.id
            Capsule()
              .fill(SemanticColor.text.scheme.style)
              .opacity(here ? 0.9 : 0.35)
              .frame(width: here ? 18 : 6, height: 6)
          }
        }
        .animation(Motion.layout.animation, value: space?.id)
        .accessibilityHidden(true)
      }
    }
    .padding(.horizontal, 14)
    .frame(maxWidth: .infinity, minHeight: SidebarMetrics.spaceCard, maxHeight: SidebarMetrics.spaceCard, alignment: .leading)
    .background { shape.fill(ground) }
    .overlay { shape.strokeBorder(isTargeted ? SemanticColor.accent.scheme.style : SemanticColor.border.scheme.style, lineWidth: isTargeted ? 2 : 0.5) }
    .contentShape(shape)
  }

  private var ground: LinearGradient {
    let tint = context.incognito ? IncognitoColors.cardFill : RGBA((space?.look ?? context.model.spaceLook).swatch)
    let strength = context.incognito ? (1.0, 1.0) : (0.62, 0.34)
    return LinearGradient(colors: [tint.color.opacity(strength.0), tint.color.opacity(strength.1)], startPoint: .topLeading, endPoint: .bottomTrailing)
  }

  @ViewBuilder
  private var mark: some View {
    if context.incognito {
      IncognitoEyes(size: 18)
    } else if let emoji = space?.emoji {
      Text(emoji)
    } else if let symbol = space?.symbol {
      Image(systemName: symbol)
    }
  }

  private var name: some View {
    Text(context.incognito ? SidebarCopy.incognito : space?.name ?? SidebarCopy.tabs)
      .textRole(.label)
      .foregroundStyle(SemanticColor.text.scheme.style)
  }
}

struct ProfileSwitch: View {
  let directory: any ProfileDirectory
  let haptics: Haptics

  @Environment(\.colorScheme) private var scheme
  @State private var isNaming = false
  @State private var name = ""
  @State private var deleting: ProfileEntry?

  var body: some View {
    let current = directory.currentProfile
    Menu {
      ForEach(directory.profiles) { profile in
        Button {
          guard profile.id != current?.id else { return }
          haptics.play(.selection)
          directory.selectProfile(id: profile.id)
        } label: {
          if profile.id == current?.id { Label(profile.name, systemImage: "checkmark") } else { Text(profile.name) }
        }
      }
      Divider()
      Button(SidebarCopy.newProfile, systemImage: "plus") {
        name = ""
        isNaming = true
      }
      if let current, current.canDelete {
        Button(SidebarCopy.deleteProfile(current.name), systemImage: "trash", role: .destructive) { deleting = current }
      }
    } label: {
      badge(current)
    }
    .menuOrder(.fixed)
    .buttonStyle(.ardiaFilled)
    .accessibilityLabel(SidebarCopy.profile)
    .accessibilityValue(current?.name ?? "")
    .alert(SidebarCopy.newProfileTitle, isPresented: $isNaming) {
      TextField(SidebarCopy.name, text: $name)
      Button(SidebarCopy.create) { directory.createProfile(name: name) }
      Button(SidebarCopy.cancel, role: .cancel) {}
    } message: {
      Text(SidebarCopy.newProfileNote)
    }
    .alert(deleting.map { SidebarCopy.deleteProfile($0.name) } ?? "", isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), presenting: deleting) { profile in
      Button(SidebarCopy.delete, role: .destructive) { directory.deleteProfile(id: profile.id) }
      Button(SidebarCopy.cancel, role: .cancel) {}
    } message: { _ in
      Text(SidebarCopy.deleteProfileNote)
    }
  }

  private func badge(_ profile: ProfileEntry?) -> some View {
    let accent = SpaceInk.accent(for: profile?.look ?? .defaultLook, dark: scheme == .dark)
    return Text(profile?.initial ?? "")
      .fixedFont(.init(size: 11, weight: .bold))
      .foregroundStyle(RGBA(accent.onFill).color)
      .frame(width: SidebarMetrics.profileMark, height: SidebarMetrics.profileMark)
      .background(RGBA(accent.fill).color, in: .circle)
      .frame(width: SidebarMetrics.profileBadge, height: SidebarMetrics.profileBadge)
      .contentShape(.rect)
  }
}

struct NewTabCard: View {
  let context: SidebarContext
  let height: CGFloat
  let look: SpaceLook

  @Environment(\.colorScheme) private var scheme

  var body: some View {
    let accent = SpaceInk.accent(for: look, dark: scheme == .dark)
    Button {
      context.model.haptics.play(.selection)
      context.board.newTab(incognito: context.incognito, in: context.model)
    } label: {
      Label(SidebarCopy.newTab, systemImage: "plus")
        .textRole(.label)
        .lineLimit(1)
        .minimumScaleFactor(0.8)
        .foregroundStyle(context.incognito ? SemanticColor.text.color : RGBA(accent.onFill).color)
        .frame(maxWidth: .infinity, minHeight: height, maxHeight: height)
        .background(context.incognito ? IncognitoColors.cardFill.color : RGBA(accent.fill).color, in: .rect(cornerRadius: Radius.card, style: .continuous))
        .contentShape(.rect(cornerRadius: Radius.card, style: .continuous))
    }
    .buttonStyle(.ardiaFilled)
    .contentShape(.contextMenuPreview, .rect(cornerRadius: Radius.card, style: .continuous))
    .contextMenu {
      Button(context.incognito ? SidebarCopy.newTab : SidebarCopy.newIncognitoTab, systemImage: context.incognito ? "plus" : "eyes") {
        context.board.newTab(incognito: !context.incognito, in: context.model)
      }
      Button(SidebarCopy.tabCards, systemImage: "square.on.square") { context.board.showCards(in: context.model) }
      if let actions = context.actions, actions.canReopenTab, !context.incognito {
        Button(SidebarCopy.reopen, systemImage: "arrow.uturn.backward") {
          context.model.sidebar.close()
          actions.reopenLastClosed()
        }
      }
    }
  }
}
#endif
