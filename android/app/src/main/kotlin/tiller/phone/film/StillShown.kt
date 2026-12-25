package tiller.phone.film

fun <T> stillShown(listed: List<T>, last: T?, isIt: (T) -> Boolean): T? =
    listed.find(isIt) ?: last?.takeIf { listed.isEmpty() && isIt(it) }
