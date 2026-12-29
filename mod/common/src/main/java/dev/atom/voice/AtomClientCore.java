package dev.atom.voice;

import dev.atom.voice.audio.AtomSpatialMath;
import dev.atom.voice.config.AtomMigration;
import dev.atom.voice.loader.GitHubModuleManager;
import dev.atom.voice.loader.ModuleManifest;
import dev.atom.voice.loader.Platform;
import dev.atom.voice.nativeapi.AtomNative;
import dev.atom.voice.ui.AtomHudState;

import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Loader-agnostic client bootstrap shared between Fabric and NeoForge (Minecraft 26.x / Java 25).
 * Loads cached native modules first or downloads them lazily from GitHub Releases.
 */
public final class AtomClientCore {
    public static final String DEFAULT_REPO = "AnarchByte0/Atom";
    public static final String DEFAULT_VERSION = "3.0.11";

    public final AtomHudState hud = new AtomHudState();
    private final Path modulesRoot;
    private final GitHubModuleManager modules;
    private AtomNative nativeApi;

    public AtomClientCore(Path gameDir) {
        this.modulesRoot = gameDir.resolve(".atom").resolve("modules");
        this.modules = GitHubModuleManager.forGitHubRelease(
                DEFAULT_REPO,
                DEFAULT_VERSION,
                this.modulesRoot
        );
    }

    public Path localCorePath() {
        Platform platform = Platform.detect();
        return modulesRoot
                .resolve(DEFAULT_VERSION)
                .resolve(platform.id())
                .resolve(platform.libraryFileName(GitHubModuleManager.MODULE_CORE.replace('-', '_')));
    }

    public Path localServerCorePath() {
        Platform platform = Platform.detect();
        return modulesRoot
                .resolve(DEFAULT_VERSION)
                .resolve(platform.id())
                .resolve(platform.libraryFileName("atom_server_core"));
    }

    /**
     * Server-side loader: prefers the tiny SFU-only `atom_server_core` library when present,
     * falling back to the full `atom_core` module.
     */
    public boolean initServerOrDownload() throws Throwable {
        Path serverLocal = localServerCorePath();
        if (Files.isRegularFile(serverLocal)) {
            AtomNative api = new AtomNative(serverLocal, true);
            api.verifyAbiVersion();
            this.nativeApi = api;
            GitHubModuleManager.pruneOldVersions(modulesRoot, DEFAULT_VERSION);
            return true;
        }
        return initLocalOrDownload();
    }

    /**
     * Prefers an already-installed module in `.atom/modules/<version>/<platform>/` (useful for
     * local test builds and offline play); falls back to downloading from GitHub Releases.
     */
    public boolean initLocalOrDownload() throws Throwable {
        Path local = localCorePath();
        if (Files.isRegularFile(local)) {
            AtomNative api = new AtomNative(local);
            api.verifyAbiVersion();
            this.nativeApi = api;
            AtomSpatialMath.bindNative(api);
            AtomMigration.bindNative(api);
            GitHubModuleManager.pruneOldVersions(modulesRoot, DEFAULT_VERSION);
            return true;
        }
        initCore();
        return false;
    }

    public void initCore() throws Throwable {
        ModuleManifest manifest = modules.fetchManifest();
        Path coreLib = modules.ensureModule(manifest, GitHubModuleManager.MODULE_CORE, (name, done, total) -> {
            hud.downloadingModule = name;
            hud.downloadPercent = total > 0 ? (int) ((done * 100) / total) : 0;
        });
        hud.downloadingModule = "";
        AtomNative api = new AtomNative(coreLib);
        api.verifyAbiVersion();
        this.nativeApi = api;
        AtomSpatialMath.bindNative(api);
        AtomMigration.bindNative(api);
    }

    public AtomNative nativeApi() {
        return nativeApi;
    }
}
