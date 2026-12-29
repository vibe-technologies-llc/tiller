package tiller.phone.store

data class SavedPrinter(
    val id: String,
    val name: String,
    val address: String,
    val likeness: String? = null,
    val authority: String? = null,
    val away: String? = null,
    val declinedAway: String? = null,
)

data class Kept(val printers: List<SavedPrinter> = emptyList(), val open: String? = null, val look: String = "")

fun Kept.stillHas(printer: SavedPrinter): Boolean = printers.any { it.id == printer.id && it.address == printer.address }

fun Kept.stillLeadsOutside(printer: SavedPrinter): Boolean =
    printers.any { it.id == printer.id && it.away == printer.away }
