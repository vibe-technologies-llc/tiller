package tiller.phone.store

import org.json.JSONObject

class Migrations(private val steps: List<(JSONObject) -> JSONObject>) {
    val newest = steps.size + 1

    fun bringUpToDate(kept: JSONObject): JSONObject {
        val found = kept.getInt(VERSION)

        if (found !in 1..newest) {
            throw NewerVersion(found, newest)
        }

        return steps.drop(found - 1).fold(kept) { older, step -> step(older) }.put(VERSION, newest)
    }

    companion object {
        const val VERSION = "version"

        val ALL = Migrations(listOf(::knowingNoAddressOutside))
    }
}

private fun knowingNoAddressOutside(older: JSONObject) = older

class NewerVersion(found: Int, supported: Int) :
    Exception("the printers were saved in version $found and this app knows $supported")
