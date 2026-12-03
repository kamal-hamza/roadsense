import Domain
import SwiftUI

extension HotspotKind {
    var title: LocalizedStringKey {
        switch self {
        case .sharpCurve: "Sharp curve"
        case .shortMerge: "Short merge"
        case .suddenStop: "Sudden stops"
        case .badRoad: "Bad road surface"
        case .swerving: "Swerving"
        }
    }

    var systemImage: String {
        switch self {
        case .sharpCurve: "arrow.turn.up.right"
        case .shortMerge: "arrow.triangle.merge"
        case .suddenStop: "exclamationmark.octagon.fill"
        case .badRoad: "road.lanes"
        case .swerving: "arrow.left.arrow.right"
        }
    }
}
