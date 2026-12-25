import javax.inject.Inject
import org.gradle.api.DefaultTask
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.FileSystemOperations
import org.gradle.api.provider.Property
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.TaskAction
import org.gradle.process.ExecOperations

abstract class CargoLibrary : DefaultTask() {
    @get:Inject
    abstract val processes: ExecOperations

    @get:Inject
    abstract val files: FileSystemOperations

    @get:Internal
    abstract val workspace: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val oldestAndroid: Property<Int>

    @get:OutputDirectory
    abstract val libraries: DirectoryProperty

    init {
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun build() {
        Phone.entries.forEach(::buildFor)
    }

    private fun buildFor(phone: Phone) {
        val tools = ndk.get().dir("toolchains/llvm/prebuilt").asFile.listFiles().orEmpty().single().resolve("bin")
        val compiler = tools.resolve("${phone.target}${oldestAndroid.get()}-clang").path
        val archiver = tools.resolve("llvm-ar").path
        val variable = phone.target.replace('-', '_')

        processes.exec {
            workingDir(workspace)
            environment("CARGO_PROFILE_MOBILE_STRIP", "none")
            environment("CARGO_TARGET_${variable.uppercase()}_LINKER", compiler)
            environment("CC_$variable", compiler)
            environment("AR_$variable", archiver)
            commandLine(
                "cargo", "rustc", "--package", "tiller-mobile", "--lib", "--crate-type", "cdylib",
                "--profile", "mobile", "--target", phone.target,
            )
        }

        files.copy {
            from(workspace.file("target/${phone.target}/mobile/libtiller_mobile.so"))
            into(libraries.dir(phone.abi))
        }
    }
}
