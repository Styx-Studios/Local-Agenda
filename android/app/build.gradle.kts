import java.io.FileInputStream
import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// Release signing comes from android/keystore.properties (git-ignored; the release workflow writes it
// from the KEYSTORE_* secrets). Without it the release build is left unsigned instead of failing.
val keystorePropsFile = rootProject.file("keystore.properties")
val keystoreProps = Properties().apply {
    if (keystorePropsFile.exists()) FileInputStream(keystorePropsFile).use { load(it) }
}

// ── Rust core (crates/ffi) through UniFFI ───────────────────────────────────────────────────────────
// Calendar rules, the .ics format, conflicts and recurrence are the SAME code as the desktop
// (localagenda-core). Three tasks, in this order:
//   cargoBuildHost  → the host library (JVM tests load it through JNA) and the base of the bindings;
//   generateUniffi  → the Kotlin bindings (app/src/generated/uniffi, out of git);
//   cargoNdk        → the .so of each ABI (app/src/main/jniLibs, out of git), always release.
// Needs: Rust (rustup) with the *-linux-android targets, `cargo install cargo-ndk` and the Android NDK.
// `-PskipNative` skips all three (when the artifacts were already generated).
val skipNative = providers.gradleProperty("skipNative").isPresent
val ffiDir = rootProject.layout.projectDirectory.dir("../crates/ffi")
val cargoTarget = layout.buildDirectory.dir("cargo")
val hostLibDir = layout.buildDirectory.dir("cargo/debug")
val generatedKotlin = layout.projectDirectory.dir("src/generated/uniffi/kotlin")
val jniLibsDir = layout.projectDirectory.dir("src/main/jniLibs")
val hostLibName = System.getProperty("os.name").lowercase().let {
    when {
        it.contains("win") -> "localagenda_ffi.dll"
        it.contains("mac") -> "liblocalagenda_ffi.dylib"
        else -> "liblocalagenda_ffi.so"
    }
}
val ffiSources = fileTree(rootProject.layout.projectDirectory.dir("..")) {
    include("crates/ffi/src/**", "crates/ffi/Cargo.*", "crates/ffi/uniffi.toml", "crates/core/src/**", "crates/core/Cargo.toml")
}

val cargoBuildHost = tasks.register<Exec>("cargoBuildHost") {
    group = "native"
    workingDir = ffiDir.asFile
    environment("CARGO_TARGET_DIR", cargoTarget.get().asFile.absolutePath)
    commandLine("cargo", "build", "--locked")
    inputs.files(ffiSources)
    outputs.dir(hostLibDir)
    enabled = !skipNative
}

val generateUniffi = tasks.register<Exec>("generateUniffi") {
    group = "native"
    dependsOn(cargoBuildHost)
    workingDir = ffiDir.asFile
    environment("CARGO_TARGET_DIR", cargoTarget.get().asFile.absolutePath)
    commandLine(
        "cargo", "run", "--locked", "--bin", "uniffi-bindgen", "--",
        "generate", "--library", hostLibDir.get().file(hostLibName).asFile.absolutePath,
        "--language", "kotlin", "--no-format",
        "--config", ffiDir.file("uniffi.toml").asFile.absolutePath,
        "--out-dir", generatedKotlin.asFile.absolutePath,
    )
    inputs.files(ffiSources)
    outputs.dir(generatedKotlin)
    enabled = !skipNative
}

// cargo-ndk finds the NDK in $ANDROID_NDK_HOME or $ANDROID_HOME/ndk/<version>.
val sdkDir = androidComponents.sdkComponents.sdkDirectory
// `-PagendaAbis=x86_64` (comma separated) limits the ABIs for day-to-day work; CI and release build all four.
val abis = (providers.gradleProperty("agendaAbis").orNull ?: "arm64-v8a,armeabi-v7a,x86_64,x86").split(",").map { it.trim() }.filter { it.isNotEmpty() }
val cargoNdk = tasks.register<Exec>("cargoNdk") {
    group = "native"
    workingDir = ffiDir.asFile
    environment("CARGO_TARGET_DIR", cargoTarget.get().asFile.absolutePath)
    if (System.getenv("ANDROID_NDK_HOME") == null) environment("ANDROID_HOME", sdkDir.get().asFile.absolutePath)
    commandLine(
        "cargo", "ndk",
        *abis.flatMap { listOf("-t", it) }.toTypedArray(),
        "-o", jniLibsDir.asFile.absolutePath,
        "build", "--release", "--locked",
    )
    inputs.files(ffiSources)
    outputs.dir(jniLibsDir)
    enabled = !skipNative
}

tasks.named("preBuild") { dependsOn(generateUniffi, cargoNdk) }
tasks.withType<Test>().configureEach {
    dependsOn(cargoBuildHost)
    // JNA finds the host library here (on Android it comes from the APK jniLibs).
    systemProperty("jna.library.path", hostLibDir.get().asFile.absolutePath)
}

android {
    namespace = "com.localagenda.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.localagenda.app"
        minSdk = 26
        targetSdk = 35
        versionName = "0.12.10"
        // Grows with every release (X*10000 + Y*100 + Z): the installer only accepts an update with a higher code.
        versionCode = (versionName ?: "0.0.0").split(".").map { it.toInt() }.let { it[0] * 10000 + it[1] * 100 + it[2] }

        vectorDrawables { useSupportLibrary = true }
        // The account type of the system-calendar copy = the application id, so debug and release keep apart.
        resValue("string", "mirror_account_type", "com.localagenda.app")
        // Emulator smoke test (CI): open the real app and see the UI come up.
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    signingConfigs {
        if (keystorePropsFile.exists()) {
            create("release") {
                storeFile = rootProject.file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
                storeType = "PKCS12"
            }
        }
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
            applicationIdSuffix = ".debug"
            resValue("string", "mirror_account_type", "com.localagenda.app.debug")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.findByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    sourceSets["main"].kotlin.srcDirs("src/main/kotlin")
    // The UniFFI bindings (made by generateUniffi; out of git).
    sourceSets["main"].kotlin.srcDirs("src/generated/uniffi/kotlin")
    sourceSets["test"].kotlin.srcDirs("src/test/kotlin", "src/sharedTest/kotlin")
    // The in-memory calendar folder serves the JVM bridge tests and the emulator tests alike.
    sourceSets["androidTest"].kotlin.srcDirs("src/androidTest/kotlin", "src/sharedTest/kotlin")

    testOptions {
        unitTests {
            isReturnDefaultValues = false
            isIncludeAndroidResources = false
            // Test stdout/stderr show in the CI log.
            all { it.testLogging.showStandardStreams = true }
        }
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

dependencies {
    // ── AndroidX core ────────────────────────────────────────────────────
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.work:work-runtime-ktx:2.9.1")
    // Home-screen widget "Next" (Compose-style API over RemoteViews).
    implementation("androidx.glance:glance-appwidget:1.1.0")
    implementation("androidx.activity:activity-compose:1.9.2")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.6")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.6")
    // Material XML themes (Theme.Material3.DayNight) for the base theme in res/values/themes.xml.
    implementation("com.google.android.material:material:1.12.0")

    // ── Compose ──────────────────────────────────────────────────────────
    val composeBom = platform("androidx.compose:compose-bom:2024.09.02")
    implementation(composeBom)
    androidTestImplementation(composeBom)
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")

    // ── Rust core (crates/ffi) through UniFFI ────────────────────────────
    // UniFFI loads the native library through JNA; the @aar delivers libjnidispatch for Android.
    implementation("net.java.dev.jna:jna:5.17.0@aar")

    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.8.1")

    // ── Tests (JVM) ──────────────────────────────────────────────────────
    // The bridge tests load the host build of the Rust library; the plain JNA jar (not the @aar) is
    // what a JVM can load.
    testImplementation("junit:junit:4.13.2")
    // android.jar's org.json is a stub on the JVM; the schedule codec needs the real one in tests.
    testImplementation("org.json:json:20240303")
    testImplementation("net.java.dev.jna:jna:5.17.0")

    // ── Instrumented tests (emulator smoke in CI) ────────────────────────
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:rules:1.6.1")
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")

    // ── Debug / preview ──────────────────────────────────────────────────
    debugImplementation("androidx.compose.ui:ui-tooling")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
}
