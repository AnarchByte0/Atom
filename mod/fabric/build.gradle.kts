plugins {
    java
    // Uncomment in CI with Gradle 9 + Java 25:
    // id("fabric-loom") version "1.10-SNAPSHOT"
}

java {
    toolchain {
        languageVersion.set(JavaLanguageVersion.of(property("java_version").toString().toInt()))
    }
}

repositories {
    maven("https://maven.fabricmc.net/")
    maven("https://maven.terraformersmc.com/releases/")
}

dependencies {
    implementation(project(":common"))
    // Fabric Loom coordinates for MC 26.3 (pure-Java thin JAR, zero bundled natives):
    // minecraft("com.mojang:minecraft:${property("minecraft_version")}")
    // mappings(loom.officialMojangMappings())
    // modImplementation("net.fabricmc:fabric-loader:${property("fabric_loader_version")}")
    // modImplementation("net.fabricmc.fabric-api:fabric-api:${property("fabric_api_version")}")
}

tasks.jar {
    val mcLabel = property("minecraft_version_label")
    archiveBaseName.set("${property("archives_base_name")}-${property("mod_version")}+mc${mcLabel}-fabric-client")
    from(project(":common").sourceSets.main.get().output)
}
