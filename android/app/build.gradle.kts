plugins {
    id("com.android.application")
}

android {
    namespace = "com.smg2.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.smg2.android"
        // Same floor as the Wario port: the runtime reads thread-locals on almost every guest call,
        // and below API 29 the NDK emulates them.
        minSdk = 29
        targetSdk = 35
        // Android installs an update only over an older versionCode; CI sets it to the run number.
        versionCode = System.getenv("SMG2_VERSION_CODE")?.toIntOrNull() ?: 1
        versionName = System.getenv("SMG2_VERSION_NAME")?.takeIf { it.isNotEmpty() } ?: "1.0.0"

        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    lint {
        checkReleaseBuilds = false
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Debug key for now: every CI build is signed the same way, so builds can update each other.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
