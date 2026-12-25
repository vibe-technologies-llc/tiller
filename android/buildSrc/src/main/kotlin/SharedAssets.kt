import com.android.ide.common.vectordrawable.Svg2Vector
import java.io.File
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction

@CacheableTask
abstract class SharedAssets : DefaultTask() {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val assets: DirectoryProperty

    @get:OutputDirectory
    abstract val resources: DirectoryProperty

    @TaskAction
    fun bringOver() {
        filesIn("fonts", "ttf").forEach { font -> font.copyTo(resource("font", "${named(font)}.ttf"), overwrite = true) }
        filesIn("icons", "svg").forEach { icon -> draw(icon, resource("drawable", "icon_${named(icon)}.xml")) }
    }

    private fun draw(icon: File, drawable: File) {
        val problems = drawable.outputStream().use { stream -> Svg2Vector.parseSvgToXml(icon.toPath(), stream) }

        check(problems.isEmpty()) { "${icon.name} cannot be drawn: $problems" }
    }

    private fun filesIn(folder: String, extension: String) =
        assets.dir(folder).get().asFile.listFiles().orEmpty().filter { it.extension == extension }

    private fun resource(kind: String, name: String) =
        resources.dir(kind).get().asFile.apply { mkdirs() }.resolve(name)

    private fun named(file: File) = file.nameWithoutExtension.lowercase().replace('-', '_')
}
