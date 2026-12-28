package dev.atom.voice.loader;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.DigestInputStream;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.time.Duration;
import java.util.Comparator;
import java.util.HexFormat;
import java.util.stream.Stream;

/**
 * Downloads optional/core Atom native modules from GitHub Releases on demand,
 * verifies SHA-256 checksums, and caches them under `.atom/modules/<version>/<platform>/`.
 */
public final class GitHubModuleManager {
    public static final String MODULE_CORE = "atom-core";
    public static final String MODULE_AUDIO_PRO = "atom-audio-pro";
    public static final String MODULE_VIDEO = "atom-video";
    public static final String MODULE_COMPAT_SVC = "atom-compat-svc";
    public static final String MODULE_COMPAT_PLASMO = "atom-compat-plasmo";

    @FunctionalInterface
    public interface ProgressListener {
        void onProgress(String moduleName, long downloadedBytes, long totalBytes);
    }

    private final HttpClient http;
    private final URI manifestUri;
    private final Path cacheRoot;
    private final Platform platform;

    public GitHubModuleManager(URI manifestUri, Path cacheRoot, Platform platform) {
        this.manifestUri = manifestUri;
        this.cacheRoot = cacheRoot;
        this.platform = platform;
        this.http = HttpClient.newBuilder()
                .connectTimeout(Duration.ofSeconds(10))
                .followRedirects(HttpClient.Redirect.NORMAL)
                .build();
    }

    public static GitHubModuleManager forGitHubRelease(String repo, String version, Path cacheRoot) {
        URI uri = URI.create("https://github.com/" + repo + "/releases/download/v" + version + "/manifest.json");
        return new GitHubModuleManager(uri, cacheRoot, Platform.detect());
    }

    /** Verifies a detached Ed25519 signature over raw `manifest.json` bytes using JDK 25 built-in crypto. */
    public static boolean verifyManifestSignature(byte[] manifestBytes, byte[] signatureBytes, byte[] x509PublicKeyDer) {
        try {
            var kf = java.security.KeyFactory.getInstance("Ed25519");
            var pubKey = kf.generatePublic(new java.security.spec.X509EncodedKeySpec(x509PublicKeyDer));
            var sig = java.security.Signature.getInstance("Ed25519");
            sig.initVerify(pubKey);
            sig.update(manifestBytes);
            return sig.verify(signatureBytes);
        } catch (Exception e) {
            return false;
        }
    }

    public ModuleManifest fetchManifest() throws IOException, InterruptedException {
        HttpRequest req = HttpRequest.newBuilder(manifestUri)
                .timeout(Duration.ofSeconds(15))
                .GET()
                .build();
        HttpResponse<String> resp = http.send(req, HttpResponse.BodyHandlers.ofString());
        if (resp.statusCode() != 200) {
            throw new IOException("Failed to fetch manifest.json: HTTP " + resp.statusCode());
        }
        return ModuleManifest.parse(resp.body());
    }

    public Path ensureModule(ModuleManifest manifest, String moduleName, ProgressListener listener)
            throws IOException, InterruptedException {
        ModuleManifest.Artifact artifact = manifest.find(moduleName, platform);
        if (artifact == null) {
            throw new IOException("Module '" + moduleName + "' unavailable for platform " + platform.id());
        }

        Path dir = cacheRoot.resolve(manifest.version()).resolve(platform.id());
        Files.createDirectories(dir);
        Path finalFile = dir.resolve(platform.libraryFileName(moduleName.replace('-', '_')));

        if (Files.isRegularFile(finalFile)) {
            String cachedHash = sha256File(finalFile);
            if (cachedHash.equalsIgnoreCase(artifact.sha256())) {
                pruneOldVersions(cacheRoot, manifest.version());
                return finalFile;
            }
            Files.deleteIfExists(finalFile);
        }

        Path tmpFile = dir.resolve(finalFile.getFileName().toString() + ".tmp");
        try {
            HttpRequest req = HttpRequest.newBuilder(URI.create(artifact.url()))
                    .timeout(Duration.ofSeconds(60))
                    .GET()
                    .build();
            HttpResponse<InputStream> resp = http.send(req, HttpResponse.BodyHandlers.ofInputStream());
            if (resp.statusCode() != 200) {
                throw new IOException("Failed to download " + moduleName + ": HTTP " + resp.statusCode());
            }

            MessageDigest md = MessageDigest.getInstance("SHA-256");
            long total = artifact.size();
            long downloaded = 0;
            byte[] buf = new byte[16 * 1024];

            try (DigestInputStream in = new DigestInputStream(resp.body(), md);
                 OutputStream out = Files.newOutputStream(tmpFile)) {
                int read;
                while ((read = in.read(buf)) >= 0) {
                    out.write(buf, 0, read);
                    downloaded += read;
                    if (listener != null) {
                        listener.onProgress(moduleName, downloaded, total);
                    }
                }
            }

            String actualHash = HexFormat.of().formatHex(md.digest());
            if (!actualHash.equalsIgnoreCase(artifact.sha256())) {
                Files.deleteIfExists(tmpFile);
                throw new SecurityException("SHA-256 mismatch for " + moduleName
                        + ": expected " + artifact.sha256() + ", got " + actualHash);
            }

            Files.move(tmpFile, finalFile, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            pruneOldVersions(cacheRoot, manifest.version());
            return finalFile;
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException("SHA-256 unavailable", e);
        } catch (Throwable t) {
            Files.deleteIfExists(tmpFile);
            throw t;
        }
    }

    /**
     * Removes cached module directories belonging to older versions under `cacheRoot`,
     * keeping only `keepVersion`. Locked files (e.g. another running game instance)
     * are skipped gracefully without failing startup.
     */
    public static int pruneOldVersions(Path cacheRoot, String keepVersion) {
        if (cacheRoot == null || keepVersion == null || keepVersion.isBlank() || !Files.isDirectory(cacheRoot)) {
            return 0;
        }
        int removed = 0;
        try (Stream<Path> children = Files.list(cacheRoot)) {
            for (Path child : children.toList()) {
                Path name = child.getFileName();
                if (name == null || keepVersion.equals(name.toString())) {
                    continue;
                }
                if (deleteRecursivelyQuietly(child)) {
                    removed++;
                }
            }
        } catch (IOException ignored) {}
        return removed;
    }

    private static boolean deleteRecursivelyQuietly(Path target) {
        boolean allDeleted = true;
        try (Stream<Path> walk = Files.walk(target)) {
            for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                try {
                    Files.deleteIfExists(p);
                } catch (IOException ignored) {
                    allDeleted = false;
                }
            }
        } catch (IOException ignored) {
            return false;
        }
        return allDeleted;
    }

    public static String sha256File(Path path) throws IOException {
        try {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[16 * 1024];
            try (InputStream in = Files.newInputStream(path)) {
                int read;
                while ((read = in.read(buf)) >= 0) {
                    md.update(buf, 0, read);
                }
            }
            return HexFormat.of().formatHex(md.digest());
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException("SHA-256 unavailable", e);
        }
    }
}
