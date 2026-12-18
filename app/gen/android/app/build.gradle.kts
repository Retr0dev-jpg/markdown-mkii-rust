import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

// The version of the workspace, as a name and as the growing number that Android compares.
val appVersion = Regex("""^version = "((\d+)\.(\d+)\.(\d+)(?:-beta\.(\d+))?)"""", RegexOption.MULTILINE)
    .find(file("../../../../Cargo.toml").readText())?.groupValues
    ?: throw GradleException("Cargo.toml has no version like 1.2.3 or 1.2.3-beta.4")
// A beta comes before its finished version: 1.2.3-beta.4 is 100200304 and 1.2.3 is 100200399.
val appCode = appVersion.subList(2, 5).fold(0) { code, part -> code * 1000 + part.toInt() } * 100 + (appVersion[5].toIntOrNull() ?: 99)

android {
    compileSdk = 37
    namespace = "io.github.retr0devjpg.mkii"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "io.github.retr0devjpg.mkii"
        minSdk = 26
        targetSdk = 37
        versionCode = appCode
        versionName = appVersion[1]
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
                jniLibs.keepDebugSymbols.add("*/armeabi-v7a/*.so")
                jniLibs.keepDebugSymbols.add("*/x86/*.so")
                jniLibs.keepDebugSymbols.add("*/x86_64/*.so")
            }
        }
        getByName("release") {
            optimization {
               enable = true
            }
            proguardFiles(
                *fileTree(".") {
                  include("**/*.pro")
                  exclude("build/**")
                }.files.toTypedArray()
            )
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_1_8
        targetCompatibility = JavaVersion.VERSION_1_8
    }
    buildFeatures {
        buildConfig = true
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_1_8
    }
}

rust {
    rootDirRel = "../../../"
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = file("tauri.build.gradle.kts"))
