package tiller.phone.printer

class Forms(private val closing: (AutoCloseable) -> Unit) {
    private val held = mutableMapOf<String, AutoCloseable>()

    @Suppress("UNCHECKED_CAST")
    fun <F : AutoCloseable> held(key: String, make: () -> F?): F? = (held[key] ?: make()?.also { held[key] = it }) as F?

    fun drop(key: String) {
        held.remove(key)?.let(closing)
    }

    fun dropAll() {
        held.values.forEach(closing)
        held.clear()
    }
}
