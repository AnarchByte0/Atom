package dev.atom.voice.loader;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Zero-dependency parser for Atom's modular GitHub Release `manifest.json`.
 * Expected shape:
 * {
 *   "version": "0.1.0",
 *   "modules": {
 *     "atom-core": {
 *       "windows-x86_64": { "url": "...", "sha256": "...", "size": 12345 }
 *     }
 *   }
 * }
 */
public record ModuleManifest(String version, Map<String, Map<String, Artifact>> modules) {
    public record Artifact(String url, String sha256, long size) {}

    private static final Pattern VERSION_RE =
            Pattern.compile("\"version\"\\s*:\\s*\"([^\"]+)\"");
    private static final Pattern ARTIFACT_RE = Pattern.compile(
            "\"([a-z0-9\\-_]+)\"\\s*:\\s*\\{([^{}]*\"url\"\\s*:\\s*\"([^\"]+)\"[^{}]*\"sha256\"\\s*:\\s*\"([a-fA-F0-9]{64})\"[^{}]*\"size\"\\s*:\\s*(\\d+)[^{}]*)\\}");

    public Artifact find(String moduleName, Platform platform) {
        Map<String, Artifact> byPlatform = modules.get(moduleName);
        if (byPlatform == null) {
            return null;
        }
        return byPlatform.get(platform.id());
    }

    public static ModuleManifest parse(String json) {
        Matcher vm = VERSION_RE.matcher(json);
        if (!vm.find()) {
            throw new IllegalArgumentException("manifest.json missing version");
        }
        String version = vm.group(1);

        Map<String, Map<String, Artifact>> modules = new LinkedHashMap<>();
        int modulesIdx = json.indexOf("\"modules\"");
        if (modulesIdx < 0) {
            return new ModuleManifest(version, modules);
        }

        // Parse each top-level module block inside "modules": { ... }
        int pos = json.indexOf('{', modulesIdx);
        if (pos < 0) {
            return new ModuleManifest(version, modules);
        }
        pos++;

        Pattern modNameRe = Pattern.compile("\"([a-z0-9\\-_]+)\"\\s*:\\s*\\{");
        while (pos < json.length()) {
            Matcher mm = modNameRe.matcher(json.substring(pos));
            if (!mm.find()) {
                break;
            }
            String moduleName = mm.group(1);
            int blockStart = pos + mm.end() - 1;
            int blockEnd = findMatchingBrace(json, blockStart);
            if (blockEnd < 0) {
                break;
            }
            String block = json.substring(blockStart, blockEnd + 1);
            Map<String, Artifact> artifacts = new LinkedHashMap<>();
            Matcher am = ARTIFACT_RE.matcher(block);
            while (am.find()) {
                String platformId = am.group(1);
                String url = am.group(3);
                String sha256 = am.group(4).toLowerCase();
                long size = Long.parseLong(am.group(5));
                artifacts.put(platformId, new Artifact(url, sha256, size));
            }
            modules.put(moduleName, artifacts);
            pos = blockEnd + 1;
        }
        return new ModuleManifest(version, modules);
    }

    private static int findMatchingBrace(String s, int openIdx) {
        int depth = 0;
        for (int i = openIdx; i < s.length(); i++) {
            char c = s.charAt(i);
            if (c == '{') depth++;
            else if (c == '}') {
                depth--;
                if (depth == 0) return i;
            }
        }
        return -1;
    }
}
