import Foundation
import TillerMobile

private let back: TimeInterval = 400 * 24 * 60 * 60
private let changesAhead = 8

func changesOf(_ zone: TimeZone, around now: Date) -> [ZoneChange] {
    let beginning = now.addingTimeInterval(-back)
    let next = sequence(state: beginning) { moment -> Date? in
        guard let change = zone.nextDaylightSavingTimeTransition(after: moment), change > moment else { return nil }

        moment = change

        return change
    }

    return ([beginning] + next.prefix(changesAhead)).map { moment in
        ZoneChange(
            sinceEpochSeconds: Int64(moment.timeIntervalSince1970.rounded(.down)),
            offsetSeconds: Int32(zone.secondsFromGMT(for: moment))
        )
    }
}
