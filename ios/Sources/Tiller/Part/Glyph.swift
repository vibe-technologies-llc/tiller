import SwiftUI
import TillerPhone

enum Glyph: String {
    case dashboard = "speedometer"
    case files = "folder"
    case queue = "list.number"
    case history = "clock.arrow.circlepath"
    case console = "terminal"
    case cameras = "video"
    case timelapse = "film"
    case lights = "lightbulb"
    case bedMesh = "square.grid.3x3"
    case machine = "cpu"
    case viewer = "cube.transparent"
    case printer = "cube"
    case file = "doc"
    case more = "ellipsis.circle"
    case newFolder = "folder.badge.plus"
    case upload = "square.and.arrow.up"
    case close = "xmark"
    case stop = "xmark.octagon"
    case up = "chevron.up"
    case down = "chevron.down"
    case back = "chevron.left"
    case further = "chevron.right"
    case key = "key"
    case across = "arrow.left.arrow.right"
    case shown = "eye"
    case hidden = "eye.slash"
    case search = "magnifyingglass"
    case settings = "gearshape"
    case parameters = "slider.horizontal.3"
    case unplugged = "wifi.slash"
    case waiting = "hourglass"
    case restart = "arrow.clockwise"
    case warning = "exclamationmark.triangle"

    init(ofTrouble name: String) {
        switch name {
        case "unplugged": self = .unplugged
        case "waiting": self = .waiting
        case "restart": self = .restart
        case "key": self = .key
        default: self = .warning
        }
    }

    init(of page: PageHere) {
        switch page {
        case .dashboard: self = .dashboard
        case .files: self = .files
        case .queue: self = .queue
        case .history: self = .history
        case .console: self = .console
        case .cameras: self = .cameras
        case .timelapse: self = .timelapse
        case .lights: self = .lights
        case .bedMesh: self = .bedMesh
        case .machine: self = .machine
        case .viewer: self = .viewer
        case .settings: self = .settings
        }
    }
}

struct GlyphView: View {
    let glyph: Glyph

    init(_ glyph: Glyph) {
        self.glyph = glyph
    }

    var body: some View {
        Image(systemName: glyph.rawValue).accessibilityHidden(true)
    }
}
