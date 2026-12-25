package tiller.phone.printer

fun morePrints(wanted: UInt, shown: Int, total: UInt, isWhole: Boolean, step: UInt): UInt? {
    val next = shown.toUInt() + step
    val areThereMore = shown.toUInt() < total || !isWhole

    return next.takeIf { areThereMore && it > wanted }
}
