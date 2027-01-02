#if os(iOS)
import SwiftUI
import UIKit

enum SidePanEvent {
  case changed(CGFloat)
  case ended(CGFloat, velocity: CGFloat)
  case cancelled
}

struct SidePan: UIGestureRecognizerRepresentable {
  var isEnabled = true
  let onEvent: (SidePanEvent) -> Void

  final class Coordinator: NSObject, UIGestureRecognizerDelegate {
    func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
      guard let pan = gestureRecognizer as? UIPanGestureRecognizer else { return false }
      let moved = pan.translation(in: nil)
      return abs(moved.x) > abs(moved.y) * 1.3
    }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldBeRequiredToFailBy other: UIGestureRecognizer) -> Bool {
      other.view is UIScrollView && other is UIPanGestureRecognizer
    }
  }

  func makeCoordinator(converter: CoordinateSpaceConverter) -> Coordinator { Coordinator() }

  func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
    let pan = UIPanGestureRecognizer()
    pan.maximumNumberOfTouches = 1
    pan.delegate = context.coordinator
    return pan
  }

  func updateUIGestureRecognizer(_ recognizer: UIPanGestureRecognizer, context: Context) {
    if recognizer.isEnabled != isEnabled { recognizer.isEnabled = isEnabled }
  }

  func handleUIGestureRecognizerAction(_ recognizer: UIPanGestureRecognizer, context: Context) {
    let x = recognizer.translation(in: nil).x
    switch recognizer.state {
    case .began, .changed: onEvent(.changed(x))
    case .ended: onEvent(.ended(x, velocity: recognizer.velocity(in: nil).x))
    case .cancelled, .failed: onEvent(.cancelled)
    default: break
    }
  }
}
#endif
