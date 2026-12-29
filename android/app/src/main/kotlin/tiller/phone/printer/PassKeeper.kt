package tiller.phone.printer

import java.util.concurrent.Executor

class PassKeeper(
    private val writePass: (String, String?) -> Boolean,
    private val keeping: Executor,
    private val main: Executor,
    private val notKept: String,
    private val notDeleted: String,
    private val tellTrouble: (String, String) -> Unit,
) {
    private val forgotten = mutableSetOf<String>()

    fun opened(id: String) {
        forgotten -= id
    }

    fun signedIn(id: String, pass: String) {
        forgotten -= id
        save(id, pass)
    }

    fun fromConnection(id: String, pass: String?) {
        if (pass == null) {
            if (forgotten.remove(id)) {
                return
            }

            keeping.execute { if (writePass(id, null)) Unit }
            return
        }

        if (id in forgotten) {
            return
        }

        save(id, pass)
    }

    fun signOut(id: String, forgetInConnection: () -> Unit) {
        forgotten += id
        forgetInConnection()
        keeping.execute {
            val isDeleted = writePass(id, null)

            main.execute {
                if (!isDeleted) {
                    tellTrouble(id, notDeleted)
                }
            }
        }
    }

    fun rejected(id: String) {
        forgotten -= id
        keeping.execute { if (writePass(id, null)) Unit }
    }

    fun forget(id: String) {
        forgotten += id
        keeping.execute { if (writePass(id, null)) Unit }
    }

    private fun save(id: String, pass: String) {
        keeping.execute {
            val isKept = writePass(id, pass)

            main.execute {
                if (!isKept) {
                    tellTrouble(id, notKept)
                }
            }
        }
    }
}
