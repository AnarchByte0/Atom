plugins {
    java
    // Uncomment in CI with Gradle 9 + Java 25:
    // id("net.neoforged.moddev") version "2.0.78"
}

java {
    toolchain {
        languageVersion.set(JavaLanguageVersion.of(property("java_version").toString().toInt()))
    }
}

repositories {
    maven("https://maven.neoforged.net/releases/")
}

dependencies {
    implementation(project(":common"))
    // ModDevGradle coordinates for MC 26.3 (pure-Java thin JAR, zero bundled natives):
    // neoforge.version = property("neoforge_version").toString()
}

tasks.jar {
    val mcLabel = property("minecraft_version_label")
    archiveBaseName.set("${property("archives_base_name")}-${property("mod_version")}+mc${mcLabel}-neoforge-client")
    from(project(":common").sourceSets.main.get().output)
}
