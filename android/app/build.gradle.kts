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

    signingConfigs {
        create("release") {
            // The stable key, from the SMG2_KEYSTORE_* variables that CI sets from its secrets. Android
            // installs an update only over an app signed with the same key, and the key must not change
            // between builds: the debug key differs on every CI machine, which is why each build used to
            // need an uninstall (and so lost the game's data).
            val path = System.getenv("SMG2_KEYSTORE_FILE")?.takeIf { it.isNotEmpty() }
            if (path != null) {
                storeFile = file(path)
                storePassword = System.getenv("SMG2_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("SMG2_KEY_ALIAS")
                keyPassword = System.getenv("SMG2_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Local builds without the variables fall back to the debug key; CI always has the stable one.
            val stable = signingConfigs.getByName("release")
            signingConfig = if (stable.storeFile != null) stable else signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}
