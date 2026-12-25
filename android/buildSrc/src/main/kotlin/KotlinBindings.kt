import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.FileSystemOperations
import org.gradle.api.tasks.InputDirectory
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

abstract class KotlinBindings : DefaultTask() {
    @get:Inject
    abstract val processes: ExecOperations

    @get:Inject
    abstract val files: FileSystemOperations

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val libraries: DirectoryProperty

    @get:OutputDirectory
    abstract val sources: DirectoryProperty

    @TaskAction
    fun write() {
        val library = libraries.file("${Phone.INTEL.abi}/libtiller_mobile.so").get().asFile.path

        files.delete { delete(sources) }

        processes.exec {
            workingDir(workspace)
            commandLine(
                "cargo", "run", "--quiet", "--package", "tiller-bindgen", "--features", "cli", "--",
                "generate", "--language", "kotlin", "--no-format",
                "--out-dir", sources.get().asFile.path, library,
            )
        }
    }
}
