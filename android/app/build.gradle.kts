import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val localProps = Properties().apply {
    val file = rootProject.file("local.properties")
    if (file.exists()) file.inputStream().use { load(it) }
}
val keystoreProps = Properties().apply {
    val file = rootProject.file("keystore.properties")
    if (file.exists()) file.inputStream().use { load(it) }
}
val releaseStoreFilePath: String? =
    keystoreProps.getProperty("storeFile") ?: System.getenv("NOTAPHILE_KEYSTORE_PATH")
val releaseStorePassword: String? =
    keystoreProps.getProperty("storePassword") ?: System.getenv("NOTAPHILE_KEYSTORE_PASSWORD")
val releaseKeyAlias: String? =
    keystoreProps.getProperty("keyAlias") ?: System.getenv("NOTAPHILE_KEY_ALIAS")
val releaseKeyPassword: String? =
    keystoreProps.getProperty("keyPassword") ?: System.getenv("NOTAPHILE_KEY_PASSWORD")
val releaseStoreFile: File? = releaseStoreFilePath?.takeIf { it.isNotBlank() }?.let { path ->
    val candidate = File(path)
    if (candidate.isAbsolute) candidate else rootProject.file(path)
}
val hasReleaseSigning = releaseStoreFile != null &&
    releaseStoreFile.exists() &&
    !releaseStorePassword.isNullOrBlank() &&
    !releaseKeyAlias.isNullOrBlank() &&
    !releaseKeyPassword.isNullOrBlank()
val sdkDir = localProps.getProperty("sdk.dir") ?: System.getenv("ANDROID_HOME")
    ?: "${System.getProperty("user.home")}/Library/Android/sdk"
val ndkVer = "27.2.12479018"
val ndkDir = "$sdkDir/ndk/$ndkVer"

android {
    namespace = "com.notaphile.app"
    compileSdk = 35
    ndkVersion = ndkVer

    defaultConfig {
        applicationId = "com.notaphile.app"
        minSdk = 29
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = releaseStoreFile
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlin {
        compilerOptions {
            jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17)
        }
    }

    sourceSets {
        getByName("main") {
            jniLibs.srcDir("src/main/jniLibs")
        }
    }

    packaging {
        jniLibs {
            pickFirsts += "lib/*/libc++_shared.so"
        }
    }
}

dependencies {
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.core:core-ktx:1.15.0")
}

val workspaceRoot = rootProject.projectDir.parentFile
val jniLibsDir = file("src/main/jniLibs")
val cargoBin = File(System.getProperty("user.home"), ".cargo/bin/cargo").let {
    if (it.exists()) it.absolutePath else "cargo"
}

fun registerCargoNdkTask(variantName: String, isRelease: Boolean) {
    tasks.register<Exec>("buildRustNdk$variantName") {
        workingDir = workspaceRoot
        executable = cargoBin

        val cargoHomeBin = File(System.getProperty("user.home"), ".cargo/bin").absolutePath
        val curPath = System.getenv("PATH") ?: ""
        environment("PATH", "$cargoHomeBin:$curPath")
        environment("ANDROID_NDK_HOME", ndkDir)

        val cmdArgs = mutableListOf(
            "ndk",
            "-t", "arm64-v8a",
            "--platform", "29",
            "--link-libcxx-shared",
            "-o", jniLibsDir.absolutePath,
            "build",
            "-p", "android-app"
        )
        if (isRelease) {
            cmdArgs.add("--release")
        }
        args = cmdArgs

        inputs.dir(File(workspaceRoot, "crates"))
        inputs.file(File(workspaceRoot, "Cargo.toml"))
        outputs.dir(File(jniLibsDir, "arm64-v8a"))

        doLast {
            val outArm64 = File(jniLibsDir, "arm64-v8a")
            outArm64.mkdirs()
            val dstLibCpp = File(outArm64, "libc++_shared.so")
            if (!dstLibCpp.exists()) {
                val hostTag = if (System.getProperty("os.name").lowercase().contains("mac")) {
                    "darwin-x86_64"
                } else {
                    "linux-x86_64"
                }
                val srcLibCpp = File(
                    ndkDir,
                    "toolchains/llvm/prebuilt/$hostTag/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so"
                )
                if (srcLibCpp.exists()) {
                    srcLibCpp.copyTo(dstLibCpp, overwrite = true)
                } else {
                    throw GradleException("libc++_shared.so not found at ${srcLibCpp.absolutePath}")
                }
            }
        }
    }
}

registerCargoNdkTask("Debug", false)
registerCargoNdkTask("Release", true)

tasks.matching { it.name == "mergeDebugJniLibFolders" }.configureEach {
    dependsOn("buildRustNdkDebug")
}
tasks.matching { it.name == "mergeReleaseJniLibFolders" }.configureEach {
    dependsOn("buildRustNdkRelease")
}
