package dev.atom.voice;

import dev.atom.voice.loader.GitHubModuleManager;
import dev.atom.voice.loader.ModuleManifest;
import dev.atom.voice.nativeapi.AtomNative;

import java.lang.foreign.MemorySegment;
import java.nio.file.Path;

/**
 * Loader-agnostic server SFU bootstrap shared between Fabric and NeoForge dedicated servers.
 */
public final class AtomServerCore {
    private final GitHubModuleManager modules;
    private AtomNative nativeApi;
    private MemorySegment sfuHandle = MemorySegment.NULL;

    public AtomServerCore(Path serverDir) {
        this.modules = GitHubModuleManager.forGitHubRelease(
                AtomClientCore.DEFAULT_REPO,
                AtomClientCore.DEFAULT_VERSION,
                serverDir.resolve(".atom").resolve("modules")
        );
    }

    public int startEmbeddedSfu(int bindPort) throws Throwable {
        ModuleManifest manifest = modules.fetchManifest();
        Path coreLib = modules.ensureModule(manifest, GitHubModuleManager.MODULE_CORE, null);
        this.nativeApi = new AtomNative(coreLib);
        this.sfuHandle = nativeApi.sfuStart(bindPort);
        if (sfuHandle.equals(MemorySegment.NULL)) {
            throw new IllegalStateException("Failed to start embedded Atom SFU on port " + bindPort);
        }
        return nativeApi.sfuLocalPort(sfuHandle);
    }

    public void stop() throws Throwable {
        if (nativeApi != null && !sfuHandle.equals(MemorySegment.NULL)) {
            nativeApi.sfuStop(sfuHandle);
            sfuHandle = MemorySegment.NULL;
        }
    }
}
