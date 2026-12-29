package tiller.phone.printer

import android.content.Intent
import java.util.concurrent.Executor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import tiller.phone.store.SavedPrinter

private const val LINK = "tiller.phone://signed-in?code=1&state=2"
private const val PAGE = "https://team.example.com/authorize"

private class Run(val away: String, val told: ErrandListener<String>) : Errand {
    val answered = mutableListOf<String>()
    var isCancelled = false
    var refusal: String? = null

    override fun answer(link: String): String? {
        answered += link
        return refusal
    }

    override fun cancel() {
        isCancelled = true
    }
}

private class Bench(hasABrowser: Boolean = true) {
    val runs = mutableListOf<Run>()
    val browsed = mutableListOf<String>()
    val signedIn = mutableListOf<Pair<String, String>>()
    val entry =
        CloudflareEntry<String>(
            { away, told -> Run(away, told).also(runs::add) },
            {
                browsed += it
                hasABrowser
            },
            Executor(Runnable::run),
            "no browser",
            "interrupted",
        ) { printer, pass ->
            signedIn += printer.id to pass
        }
}

private val SHED = SavedPrinter("shed", "Shed", "shed.local", away = "https://shed.example.com")

class SigningInAwayTest {
    private fun Bench.words() = (entry.current?.step as? AwayStep.SetBack)?.words

    @Test
    fun `signing in opens the page and hands on the pass`() {
        val bench = Bench()

        bench.entry.begin(SHED)
        bench.runs.single().told.openPage(PAGE)
        bench.entry.answer(LINK)
        bench.runs.single().told.signedIn("pass")

        assertEquals("https://shed.example.com", bench.runs.single().away)
        assertEquals(listOf(PAGE), bench.browsed)
        assertEquals(listOf(LINK), bench.runs.single().answered)
        assertEquals(listOf("shed" to "pass"), bench.signedIn)
        assertNull(bench.entry.current)
    }

    @Test
    fun `a printer only known by one address signs in there`() {
        val bench = Bench()

        bench.entry.begin(SHED.copy(away = null))

        assertEquals("shed.local", bench.runs.single().away)
    }

    @Test
    fun `an answer is taken once`() {
        val bench = Bench()

        bench.entry.begin(SHED)
        bench.runs.single().told.openPage(PAGE)
        bench.entry.answer(LINK)
        bench.entry.answer(LINK)

        assertEquals(listOf(LINK), bench.runs.single().answered)
    }

    @Test
    fun `an answer nobody waits for is ignored`() {
        val bench = Bench()

        bench.entry.answer(LINK)

        assertNull(bench.entry.current)

        bench.entry.begin(SHED)
        bench.entry.cancel()
        bench.entry.answer(LINK)

        assertTrue(bench.runs.single().answered.isEmpty())
        assertNull(bench.entry.current)
    }

    @Test
    fun `an answer that is refused is told and the sign-in goes on waiting`() {
        val bench = Bench()

        bench.entry.begin(SHED)
        bench.runs.single().told.openPage(PAGE)
        bench.runs.single().refusal = "another sign-in"
        bench.entry.answer(LINK)

        assertEquals(AwayStep.InTheBrowser(PAGE, "another sign-in"), bench.entry.current?.step)

        bench.runs.single().refusal = null
        bench.entry.answer(LINK)

        assertEquals(AwayStep.InTheBrowser(PAGE), bench.entry.current?.step)
        assertEquals(2, bench.runs.single().answered.size)
    }

    @Test
    fun `cancelling ends the errand and nothing it says afterwards counts`() {
        val bench = Bench()

        bench.entry.begin(SHED)
        bench.entry.cancel()
        bench.runs.single().told.openPage(PAGE)
        bench.runs.single().told.signedIn("late")

        assertTrue(bench.runs.single().isCancelled)
        assertTrue(bench.browsed.isEmpty())
        assertTrue(bench.signedIn.isEmpty())
    }

    @Test
    fun `a failure is told in its words and can be tried again`() {
        val bench = Bench()

        bench.entry.begin(SHED)
        bench.runs.single().told.failed("Cloudflare said no.")

        assertEquals("Cloudflare said no.", bench.words())
        assertTrue(bench.runs.single().isCancelled)
        assertNull(bench.entry.waitsFor)

        bench.entry.again()

        assertEquals(2, bench.runs.size)
        assertEquals(AwayStep.Asking, bench.entry.current?.step)
    }

    @Test
    fun `a phone without a browser is told and the errand ends`() {
        val bench = Bench(hasABrowser = false)

        bench.entry.begin(SHED)
        bench.runs.single().told.openPage(PAGE)

        assertEquals("no browser", bench.words())
        assertTrue(bench.runs.single().isCancelled)
    }

    @Test
    fun `an app made anew while the browser was in front says to sign in again`() {
        val bench = Bench()

        bench.entry.wasInterrupted(SHED)
        bench.entry.answer(LINK)

        assertEquals("interrupted", bench.words())
        assertTrue(bench.runs.isEmpty())
        assertNull(bench.entry.waitsFor)
    }

    @Test
    fun `only a sign-in link of the app's own that is new is an answer`() {
        val view = Intent.ACTION_VIEW

        assertEquals(LINK, signInAnswer(view, LINK, 0, "tiller.phone"))
        assertNull(signInAnswer(view, LINK, Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY, "tiller.phone"))
        assertNull(signInAnswer(view, "content://files/part.gcode", 0, "tiller.phone"))
        assertNull(signInAnswer(view, "other.app://signed-in", 0, "tiller.phone"))
        assertNull(signInAnswer(Intent.ACTION_SEND, LINK, 0, "tiller.phone"))
        assertNull(signInAnswer(view, null, 0, "tiller.phone"))
    }
}
