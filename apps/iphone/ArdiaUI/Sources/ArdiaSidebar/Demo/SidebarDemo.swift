import ArdiaShell
import Observation

public enum SidebarDemo {
  public static func pins(shown: Bool) -> any SidePinStore {
    DemoPins(shown ? full : .none)
  }

  static let full = SidePins(
    favorites: [
      pin("fav-mail", "Mail", "https://mail.google.com/"),
      pin("fav-calendar", "Calendar", "https://calendar.google.com/"),
      pin("fav-github", "GitHub", "https://github.com/"),
      SidePin(key: "fav-news", title: "News", kind: .folder([
        SideLink(key: "news-hn", title: "Hacker News", url: "https://news.ycombinator.com/"),
        SideLink(key: "news-verge", title: "The Verge", url: "https://www.theverge.com/"),
      ])),
    ],
    pinned: [
      pin("pin-linear", "Linear", "https://linear.app/"),
      pin("pin-figma", "Figma", "https://www.figma.com/"),
    ]
  )

  private static func pin(_ key: String, _ title: String, _ url: String) -> SidePin {
    SidePin(link: SideLink(key: key, title: title, url: url))
  }
}

@Observable
final class DemoPins: SidePinStore {
  private var pins: SidePins
  private var count = 0

  init(_ pins: SidePins) {
    self.pins = pins
  }

  func pins(in space: String?) -> SidePins { pins }

  func pin(url: String, title: String, at spot: PinSpot, in space: String?) async -> String? {
    count += 1
    let key = "demo-\(count)"
    put(SidePin(link: SideLink(key: key, title: title, url: url)), at: spot)
    return key
  }

  func move(_ key: String, to spot: PinSpot, in space: String?) async -> Bool {
    guard let pin = (pins.favorites + pins.pinned).first(where: { $0.key == key }) else { return false }
    drop(key)
    put(pin, at: spot)
    return true
  }

  func unpin(_ key: String, in space: String?) async -> Bool {
    drop(key)
    return true
  }

  private func drop(_ key: String) {
    pins.favorites.removeAll { $0.key == key }
    pins.pinned.removeAll { $0.key == key }
  }

  private func put(_ pin: SidePin, at spot: PinSpot) {
    switch spot {
    case .favorites: pins.favorites.append(pin)
    case .pinned: pins.pinned.append(pin)
    }
  }
}
