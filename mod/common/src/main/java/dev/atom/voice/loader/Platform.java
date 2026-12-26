package dev.atom.voice.loader;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;

/**
 * Detects the current OS/architecture tag matching GitHub Release native artifacts.
 */
public enum Platform {
    WINDOWS_X86_64("windows-x86_64", "dll", ""),
    WINDOWS_AARCH64("windows-aarch64", "dll", ""),
    LINUX_X86_64("linux-x86_64", "so", "lib"),
    LINUX_AARCH64("linux-aarch64", "so", "lib"),
    LINUX_X86_64_MUSL("linux-x86_64-musl", "so", "lib"),
    LINUX_AARCH64_MUSL("linux-aarch64-musl", "so", "lib"),
    LINUX_RISCV64("linux-riscv64", "so", "lib"),
    FREEBSD_X86_64("freebsd-x86_64", "so", "lib"),
    MACOS_AARCH64("macos-aarch64", "dylib", "lib"),
    MACOS_X86_64("macos-x86_64", "dylib", "lib");

    private final String id;
    private final String extension;
    private final String prefix;

    Platform(String id, String extension, String prefix) {
        this.id = id;
        this.extension = extension;
        this.prefix = prefix;
    }

    public String id() {
        return id;
    }

    public String libraryFileName(String baseName) {
        return prefix + baseName + "." + extension;
    }

    public static Platform detect() {
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        String arch = System.getProperty("os.arch", "").toLowerCase(Locale.ROOT);
        boolean isArm64 = arch.contains("aarch64") || arch.contains("arm64");

        if (os.contains("win")) {
            return isArm64 ? WINDOWS_AARCH64 : WINDOWS_X86_64;
        }
        if (os.contains("mac") || os.contains("darwin")) {
            return isArm64 ? MACOS_AARCH64 : MACOS_X86_64;
        }
        if (os.contains("freebsd")) {
            return FREEBSD_X86_64;
        }
        if (arch.contains("riscv64")) {
            return LINUX_RISCV64;
        }
        if (isMuslLinux()) {
            return isArm64 ? LINUX_AARCH64_MUSL : LINUX_X86_64_MUSL;
        }
        return isArm64 ? LINUX_AARCH64 : LINUX_X86_64;
    }

    private static boolean isMuslLinux() {
        if (Files.exists(Path.of("/etc/alpine-release"))) {
            return true;
        }
        boolean hasMuslLoader = Files.exists(Path.of("/lib/ld-musl-x86_64.so.1"))
                || Files.exists(Path.of("/lib/ld-musl-aarch64.so.1"));
        boolean hasGlibcLoader = Files.exists(Path.of("/lib64/ld-linux-x86-64.so.2"))
                || Files.exists(Path.of("/lib/ld-linux-aarch64.so.1"));
        return hasMuslLoader && !hasGlibcLoader;
    }
}
