package tiller.phone.store

import org.json.JSONArray
import org.json.JSONObject

fun Kept.written(version: Int): String =
    JSONObject()
        .put(Migrations.VERSION, version)
        .put("open", open)
        .put("look", look)
        .put("printers", JSONArray(printers.map(::written)))
        .toString(2)

fun keptIn(json: JSONObject): Kept {
    val printers = json.getJSONArray("printers")

    return Kept(
        printers = List(printers.length()) { index -> printerIn(printers.getJSONObject(index)) },
        open = json.textOrNull("open"),
        look = json.getString("look"),
    )
}

private fun written(printer: SavedPrinter) =
    JSONObject()
        .put("id", printer.id)
        .put("name", printer.name)
        .put("address", printer.address)
        .put("likeness", printer.likeness)
        .put("authority", printer.authority)
        .put("away", printer.away)
        .put("declinedAway", printer.declinedAway)

private fun printerIn(json: JSONObject) =
    SavedPrinter(
        id = json.getString("id"),
        name = json.getString("name"),
        address = json.getString("address"),
        likeness = json.textOrNull("likeness"),
        authority = json.textOrNull("authority"),
        away = json.textOrNull("away"),
        declinedAway = json.textOrNull("declinedAway"),
    )

private fun JSONObject.textOrNull(name: String) = if (isNull(name)) null else getString(name)
