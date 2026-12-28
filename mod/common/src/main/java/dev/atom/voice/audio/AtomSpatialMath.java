package dev.atom.voice.audio;

/**
 * Shared 3D proximity audio attenuation, stereo panning, and video LOD math
 * used by both Fabric and NeoForge client adapters.
 */
public final class AtomSpatialMath {
    private AtomSpatialMath() {}

    public record SpatialResult(float volume, float pan, double distance, int screenPx) {}

    public static float computePan(double dx, double dz, double dist, float listenerYawDeg) {
        if (dist <= 0.01) return 0f;
        double yawRad = Math.toRadians(listenerYawDeg);
        double rightX = -Math.cos(yawRad);
        double rightZ = -Math.sin(yawRad);
        return (float) ((dx * rightX + dz * rightZ) / dist);
    }

    public static float computeLinearFalloff(double dist, float radius) {
        if (radius <= 0f) return 1.0f;
        return Math.max(0f, 1.0f - (float) Math.min(dist, radius) / radius);
    }

    public static float computeAtomFalloff(double dist, float maxDist, float attenFactor) {
        if (maxDist <= 0f) return 1.0f;
        double normDist = Math.max(0.0, Math.min(1.0, dist / maxDist));
        double exp = attenFactor > 0f ? (1.0 / attenFactor) : 1.0;
        return Math.max(0f, 1.0f - (float) Math.pow(normDist, exp));
    }

    /**
     * Perceptual distance attenuation curve matching Sound Physics Remastered / real-world hearing:
     * full volume within 2 blocks, smooth inverse-power drop-off beyond 2 blocks, and exact 0 at {@code radius}.
     */
    public static float computeDistanceFalloff(double dist, float radius, float attenFactor) {
        if (radius <= 0f) return 1.0f;
        if (dist <= 2.0) return 1.0f;
        if (dist >= radius) return 0.0f;
        double norm = (dist - 2.0) / Math.max(1.0, radius - 2.0);
        double power = 1.85 * Math.max(0.25, attenFactor);
        return (float) Math.pow(1.0 - norm, power);
    }

    public static int computeScreenPx(double dist) {
        return (int) Math.max(0, Math.min(480, 180.0 / Math.max(1.0, dist)));
    }

    public static SpatialResult computePeerSpatial(
            double lx,
            double ly,
            double lz,
            float listenerYawDeg,
            double tx,
            double ty,
            double tz,
            boolean inGroup,
            boolean compatMode,
            float radiusOrMaxDist,
            float attenFactor,
            boolean locallyMuted,
            float playerVolume
    ) {
        double dx = tx - lx;
        double dy = ty - ly;
        double dz = tz - lz;
        double dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
        float pan = inGroup ? 0f : computePan(dx, dz, dist, listenerYawDeg);
        float baseVol = inGroup ? 1.0f : computeDistanceFalloff(dist, radiusOrMaxDist, attenFactor);
        float vol = locallyMuted ? 0f : baseVol * playerVolume;
        return new SpatialResult(vol, pan, dist, computeScreenPx(dist));
    }
}
