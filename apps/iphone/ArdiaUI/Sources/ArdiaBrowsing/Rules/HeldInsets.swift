import ArdiaDesign
import SwiftUI

enum HeldInsets {
  static func whileMoving(deck: DeckTransitionPhase?, pager: BarPager, besideSidebar: Bool = false, safe: EdgeInsets) -> EdgeInsets? {
    let movesWithDeck = deck.map { $0 != .idle } ?? false
    return movesWithDeck || besideSidebar || pager.isMoving || pager.isHeld ? safe : nil
  }
}
