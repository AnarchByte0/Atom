package dev.atom.voice.audio;

import dev.atom.voice.nativeapi.AtomNative;

/**
 * Shared 3D proximity audio attenuation, stereo panning, and video LOD math
 * used by both Fabric and NeoForge client adapters.
 * Delegates to Rust {@code atom_audio_compute_spatial_3d} when native is bound.
 */
public final class AtomSpatialMath {
    private static volatile AtomNative NATIVE;

    private AtomSpatialMath() {}

    public static void bindNative(AtomNative api) {
        NATIVE = api;
    }

    public record SpatialResult(float volume, float pan, double distance, int screenPx) {}

    public record FullSpatial3d(float volume, float pan, float frontDot, float elevDot, int screenPx) {}

    public static float computePan(double dx, double dz, double dist, float listenerYawDeg) {
        if (dist <= 0.01) return 0f;
        double yawRad = Math.toRadians(listenerYawDeg);
        double rightX = -Math.cos(yawRad);
        double rightZ = -Math.sin(yawRad);
        return (float) ((dx * rightX + dz * rightZ) / dist);
    }

    /**
     * Dot product between listener's look direction and the vector toward the speaker:
     * {@code +1.0} directly in front, {@code 0.0} to the side, {@code -1.0} directly behind.
     */
    public static float computeFrontDot(double dx, double dy, double dz, double dist, float yawDeg, float pitchDeg) {
        if (dist <= 0.01) return 1.0f;
        double yawRad = Math.toRadians(yawDeg);
        double pitchRad = Math.toRadians(pitchDeg);
        double cosPitch = Math.cos(pitchRad);
        double lookX = -Math.sin(yawRad) * cosPitch;
        double lookY = -Math.sin(pitchRad);
        double lookZ = Math.cos(yawRad) * cosPitch;
        double dot = (dx * lookX + dy * lookY + dz * lookZ) / dist;
        return (float) Math.max(-1.0, Math.min(1.0, dot));
    }

    /** Normalized elevation of speaker relative to listener: {@code -1.0} below .. {@code +1.0} above. */
    public static float computeElevDot(double dy, double dist) {
        if (dist <= 0.01) return 0f;
        return (float) Math.max(-1.0, Math.min(1.0, dy / dist));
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
        AtomNative api = NATIVE;
        if (api != null) {
            float[] r = api.audioComputeSpatial3d(
                    lx, ly, lz, listenerYawDeg, 0f,
                    tx, ty, tz, radiusOrMaxDist, attenFactor, inGroup
            );
            if (r != null) {
                float vol = locallyMuted ? 0f : r[0] * playerVolume;
                return new SpatialResult(vol, r[1], dist, Math.round(r[4]));
            }
        }
        float pan = inGroup ? 0f : computePan(dx, dz, dist, listenerYawDeg);
        float baseVol = inGroup ? 1.0f : computeDistanceFalloff(dist, radiusOrMaxDist, attenFactor);
        float vol = locallyMuted ? 0f : baseVol * playerVolume;
        return new SpatialResult(vol, pan, dist, computeScreenPx(dist));
    }

    /** Computes full 3D spatial parameters via Rust {@code atom_audio_compute_spatial_3d} (with Java fallback). */
    public static FullSpatial3d computeFullSpatial3d(
            double lx, double ly, double lz,
            float yawDeg, float pitchDeg,
            double tx, double ty, double tz,
            float radius, float attenFactor, boolean inGroup
    ) {
        AtomNative api = NATIVE;
        if (api != null) {
            float[] r = api.audioComputeSpatial3d(
                    lx, ly, lz, yawDeg, pitchDeg,
                    tx, ty, tz, radius, attenFactor, inGroup
            );
            if (r != null && r.length >= 5) {
                return new FullSpatial3d(r[0], r[1], r[2], r[3], Math.round(r[4]));
            }
        }
        double dx = tx - lx;
        double dy = ty - ly;
        double dz = tz - lz;
        double dist = Math.sqrt(dx * dx + dy * dy + dz * dz);
        float pan = inGroup ? 0f : computePan(dx, dz, dist, yawDeg);
        float frontDot = computeFrontDot(dx, dy, dz, dist, yawDeg, pitchDeg);
        float elevDot = computeElevDot(dy, dist);
        float vol = inGroup ? 1.0f : computeDistanceFalloff(dist, radius, attenFactor);
        return new FullSpatial3d(vol, pan, frontDot, elevDot, computeScreenPx(dist));
    }
}
