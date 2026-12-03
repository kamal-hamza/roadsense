import Foundation

/// A hard acceleration, swerve, or bump during a drive. All are uploaded, since any of them can mark a hazard.
public struct JoltRecord: Hashable, Sendable, Codable {
    public enum Kind: String, Hashable, Sendable, Codable {
        case hardAcceleration
        case swerve
        case bump
    }

    public let kind: Kind
    /// Direction of travel, in degrees from true north.
    public let course: Double?
    /// Speed at the peak, in m/s.
    public let speed: Double?
    /// Peak acceleration in g: forward for accelerations, sideways for swerves, vertical for bumps.
    public let peakAcceleration: Double
    /// A few GPS fixes around the peak, so the backend can place it on a road and direction.
    public let trace: [TracePoint]

    public init(kind: Kind, course: Double?, speed: Double?, peakAcceleration: Double, trace: [TracePoint]) {
        self.kind = kind
        self.course = course
        self.speed = speed
        self.peakAcceleration = peakAcceleration
        self.trace = trace
    }

    /// The same record with a different trace (used when trimming fixes near home or work).
    public func withTrace(_ newTrace: [TracePoint]) -> JoltRecord {
        JoltRecord(kind: kind, course: course, speed: speed, peakAcceleration: peakAcceleration, trace: newTrace)
    }
}
