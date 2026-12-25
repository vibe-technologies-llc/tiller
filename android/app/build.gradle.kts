plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

val workspace = rootProject.layout.projectDirectory.dir("..")
val manifest = providers.fileContents(workspace.file("Cargo.toml")).asText
val release = manifest.map { text -> Regex("""\[workspace\.package]\nversion = "(.+)"""").find(text)!!.groupValues[1] }
val (major, minor, patch) = release.get().split('.').map(String::toInt)
val keyOfYourOwn = providers.gradleProperty("tiller.signing.store")
val oldest = 26

android {
    namespace = "tiller.phone"
    ndkVersion = "30.0.16248370"

    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = providers.gradleProperty("tiller.applicationId").getOrElse("tiller.phone")
        minSdk = oldest
        targetSdk = 37
        versionCode = major * 1_000_000 + minor * 1_000 + patch
        versionName = release.get()

        ndk {
            abiFilters += Phone.entries.map(Phone::abi)
        }
    }

    signingConfigs {
        if (keyOfYourOwn.isPresent) {
            create("given") {
                storeFile = file(keyOfYourOwn.get())
                storePassword = providers.gradleProperty("tiller.signing.storePassword").get()
                keyAlias = providers.gradleProperty("tiller.signing.alias").get()
                keyPassword = providers.gradleProperty("tiller.signing.keyPassword").orNull ?: storePassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            signingConfig = signingConfigs.findByName("given") ?: signingConfigs.getByName("debug")
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    buildFeatures {
        compose = true
    }

    dependenciesInfo {
        includeInApk = false
    }

    lint {
        warningsAsErrors = true
        disable += listOf("InsecureBaseConfiguration", "ChromeOsAbiSupport")
    }
}

val cargoLibrary = tasks.register<CargoLibrary>("cargoLibrary") {
    this.workspace = project.rootProject.layout.projectDirectory.dir("..")
    ndk = androidComponents.sdkComponents.ndkDirectory
    oldestAndroid = oldest
    libraries = layout.buildDirectory.dir("generated/cargo")
}

val kotlinBindings = tasks.register<KotlinBindings>("kotlinBindings") {
    this.workspace = project.rootProject.layout.projectDirectory.dir("..")
    libraries = cargoLibrary.flatMap(CargoLibrary::libraries)
    sources = layout.buildDirectory.dir("generated/bindings")
}

val sharedAssets = tasks.register<SharedAssets>("sharedAssets") {
    assets = workspace.dir("assets")
    resources = layout.buildDirectory.dir("generated/assets")
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargoLibrary, CargoLibrary::libraries)
        variant.sources.kotlin?.addGeneratedSourceDirectory(kotlinBindings, KotlinBindings::sources)
        variant.sources.res?.addGeneratedSourceDirectory(sharedAssets, SharedAssets::resources)
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.activity.compose)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.compose.ui)
    implementation(libs.coroutines.android)
    implementation(libs.jna) { artifact { type = "aar" } }

    testImplementation(libs.json)
    testImplementation(libs.junit)
}
