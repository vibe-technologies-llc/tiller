package tiller.phone.printer

class Forms {
    private val held = mutableMapOf<String, AutoCloseable>()

    @Suppress("UNCHECKED_CAST")
    fun <F : AutoCloseable> held(key: String, make: () -> F?): F? = (held[key] ?: make()?.also { held[key] = it }) as F?

    fun drop(key: String) {
        held.remove(key)?.close()
    }

    fun dropAll() {
        held.values.forEach(AutoCloseable::close)
        held.clear()
    }
}
