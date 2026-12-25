package tiller.phone.printer

import java.time.Duration
import java.time.Instant
import java.time.ZoneId
import uniffi.tiller_mobile.ZoneChange

private val BACK = Duration.ofDays(400)
private const val CHANGES_AHEAD = 8

fun changesOf(zone: ZoneId, now: Instant): List<ZoneChange> {
    val beginning = now - BACK
    val first = ZoneChange(beginning.epochSecond, zone.rules.getOffset(beginning).totalSeconds)
    val next = generateSequence(zone.rules.nextTransition(beginning)) { zone.rules.nextTransition(it.instant) }

    return listOf(first) +
        next.take(CHANGES_AHEAD).map { ZoneChange(it.instant.epochSecond, it.offsetAfter.totalSeconds) }
}
