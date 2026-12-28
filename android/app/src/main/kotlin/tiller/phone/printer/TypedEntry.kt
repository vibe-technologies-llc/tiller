package tiller.phone.printer

data class TypedEntry(val typed: String? = null) {
    fun entered(reported: String) = typed ?: reported

    fun shown(reported: String, held: String?) = held ?: entered(reported)

    fun typing(text: String, shown: String) = if (text == shown) this else TypedEntry(text)

    fun dragged(held: String?) = if (held == null) this else TypedEntry()

    fun sent(refused: String?) = if (refused == null) TypedEntry() else this
}
