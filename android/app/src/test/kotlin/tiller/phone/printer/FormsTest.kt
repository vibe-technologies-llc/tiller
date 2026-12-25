package tiller.phone.printer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

class FormsTest {
    private class Form : AutoCloseable {
        var closed = 0

        override fun close() {
            closed += 1
        }
    }

    @Test
    fun `a form is made once and held until it is dropped`() {
        val forms = Forms(AutoCloseable::close)

        val made = forms.held("preset") { Form() }
        val again = forms.held("preset") { Form() }

        assertSame(made, again)

        forms.drop("preset")

        assertEquals(1, made?.closed)
        assertNotSame(made, forms.held("preset") { Form() })
    }

    @Test
    fun `a form that cannot be made is not held`() {
        val forms = Forms(AutoCloseable::close)

        val none = forms.held<Form>("theme") { null }

        assertNull(none)
    }

    @Test
    fun `leaving a printer closes every form`() {
        val forms = Forms(AutoCloseable::close)
        val first = forms.held("first") { Form() }
        val second = forms.held("second") { Form() }

        forms.dropAll()

        assertEquals(listOf(1, 1), listOf(first?.closed, second?.closed))
    }
}
