package dev.atom.voice.fabric.compat;

import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.ClipContext;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;

import java.lang.reflect.Field;
import java.lang.reflect.Method;

/**
 * Clean-room runtime acoustic bridge for Sound Physics Remastered (`sound_physics_remastered`).
 *
 * Zero compile-time dependency on Sound Physics Remastered (keeps Atom MIT/Apache-2.0).
 * When SPR is installed and enabled, Atom's 3D Rust voice mixer uses SPR's per-block
 * occlusion/reflectivity tables, attenuation factor, reverb gain, block absorption,
 * and underwater filter. Otherwise callers fall back to Atom's built-in scanner.
 */
public final class SoundPhysicsBridge {
    private static final String MOD_ID = "sound_physics_remastered";
    private static final float RAY_MAX_DIST = 16.0f;
    private static final int MAX_OCCLUSION_STEPS = 48;

    private static final Vec3[] REVERB_DIRS = buildReverbDirs();

    private boolean loaded = false;
    private Field fConfig;
    private Field fOcclusionConfig;
    private Field fReflectivityConfig;

    private Field fEnabled;
    private Field fReverbGain;
    private Field fBlockAbsorption;
    private Field fAttenuationFactor;
    private Field fUnderwaterFilter;

    private Method mConfigEntryGet;
    private Method mGetBlockDefValue;

    public void init() {
        loaded = false;
        if (!FabricLoader.getInstance().isModLoaded(MOD_ID)) {
            return;
        }
        try {
            Class<?> modCls = Class.forName("com.sonicether.soundphysics.SoundPhysicsMod");
            fConfig = modCls.getField("CONFIG");
            fOcclusionConfig = modCls.getField("OCCLUSION_CONFIG");
            fReflectivityConfig = modCls.getField("REFLECTIVITY_CONFIG");

            Class<?> cfgCls = Class.forName("com.sonicether.soundphysics.config.SoundPhysicsConfig");
            fEnabled = cfgCls.getField("enabled");
            fReverbGain = cfgCls.getField("reverbGain");
            fBlockAbsorption = cfgCls.getField("blockAbsorption");
            fAttenuationFactor = cfgCls.getField("attenuationFactor");
            fUnderwaterFilter = cfgCls.getField("underwaterFilter");

            Class<?> entryCls = Class.forName("de.maxhenkel.sound_physics_remastered.configbuilder.entry.ConfigEntry");
            mConfigEntryGet = entryCls.getMethod("get");

            Class<?> blockCfgBase = Class.forName("com.sonicether.soundphysics.config.blocksound.BlockSoundConfigBase");
            mGetBlockDefValue = blockCfgBase.getMethod("getBlockDefinitionValue", BlockState.class);

            loaded = true;
            System.out.println("[Atom] Sound Physics Remastered acoustic bridge active");
        } catch (Throwable t) {
            loaded = false;
            System.out.println("[Atom] Sound Physics Remastered detected but bridge init failed: "
                    + t.getClass().getSimpleName() + ": " + t.getMessage());
        }
    }

    public boolean isLoaded() {
        return loaded;
    }

    public boolean isActive() {
        if (!loaded) return false;
        try {
            Object cfg = fConfig.get(null);
            if (cfg == null) return false;
            return getBoolean(cfg, fEnabled, false);
        } catch (Throwable t) {
            return false;
        }
    }

    public float attenuationFactor() {
        if (!isActive()) return 1.0f;
        try {
            Object cfg = fConfig.get(null);
            return clamp(getFloat(cfg, fAttenuationFactor, 1.0f), 0.25f, 3.0f);
        } catch (Throwable t) {
            return 1.0f;
        }
    }

    /**
     * Evaluates material-aware occlusion between {@code from} and {@code to} using SPR's
     * {@code OCCLUSION_CONFIG} and {@code blockAbsorption} / {@code underwaterFilter}.
     * Returns {@code -1f} when SPR is absent or disabled.
     */
    public float evaluateOcclusion(Minecraft mc, Vec3 from, Vec3 to) {
        if (!isActive() || mc.level == null) return -1.0f;
        try {
            Object cfg = fConfig.get(null);
            Object occCfg = fOcclusionConfig.get(null);
            if (cfg == null || occCfg == null) return -1.0f;

            float absorption = clamp(getFloat(cfg, fBlockAbsorption, 1.0f), 0.0f, 4.0f);
            float underwaterFilter = clamp(getFloat(cfg, fUnderwaterFilter, 0.0f), 0.0f, 1.0f);

            Vec3 delta = to.subtract(from);
            double dist = delta.length();
            float occ = 0.0f;

            if (dist > 0.05) {
                Vec3 dir = delta.scale(1.0 / dist);
                int steps = Math.min(MAX_OCCLUSION_STEPS, (int) Math.ceil(dist / 0.5));
                long lastPosKey = Long.MIN_VALUE;
                for (int i = 1; i < steps; i++) {
                    double t = i * 0.5;
                    if (t >= dist) break;
                    Vec3 p = from.add(dir.scale(t));
                    BlockPos bp = BlockPos.containing(p);
                    long key = bp.asLong();
                    if (key == lastPosKey) continue;
                    lastPosKey = key;

                    BlockState state = mc.level.getBlockState(bp);
                    if (state.isAir()) continue;
                    float blockOcc = getBlockValue(occCfg, state);
                    if (blockOcc > 0.0f) {
                        occ += blockOcc * absorption * 0.35f;
                        if (occ >= 1.0f) {
                            occ = 1.0f;
                            break;
                        }
                    }
                }
            }

            if (mc.player != null && mc.player.isUnderWater()) {
                occ += (1.0f - underwaterFilter) * 0.65f;
            }
            return clamp(occ, 0.0f, 1.0f);
        } catch (Throwable t) {
            return -1.0f;
        }
    }

    /**
     * Casts 14 directional rays (6 cardinal + 8 diagonal) to estimate enclosed room reverb
     * using SPR's {@code REFLECTIVITY_CONFIG} and {@code reverbGain}.
     * Returns {@code -1f} when SPR is absent or disabled.
     */
    public float evaluateReverbRoomSize(Minecraft mc, Vec3 eyePos) {
        if (!isActive() || mc.level == null || mc.player == null) return -1.0f;
        try {
            Object cfg = fConfig.get(null);
            Object reflCfg = fReflectivityConfig.get(null);
            if (cfg == null || reflCfg == null) return -1.0f;

            float reverbGain = clamp(getFloat(cfg, fReverbGain, 1.0f), 0.0f, 4.0f);
            float weightedSum = 0.0f;
            int hits = 0;

            for (Vec3 dir : REVERB_DIRS) {
                Vec3 end = eyePos.add(dir.scale(RAY_MAX_DIST));
                BlockHitResult hit = mc.level.clip(new ClipContext(
                        eyePos, end, ClipContext.Block.COLLIDER, ClipContext.Fluid.NONE, mc.player));
                if (hit.getType() == HitResult.Type.BLOCK) {
                    hits++;
                    BlockState state = mc.level.getBlockState(hit.getBlockPos());
                    float refl = clamp(getBlockValue(reflCfg, state), 0.0f, 2.0f);
                    double hitDist = hit.getLocation().distanceTo(eyePos);
                    float distWeight = 1.0f - clamp((float) (hitDist / RAY_MAX_DIST), 0.0f, 1.0f);
                    // Enclosed spaces with reflective materials (stone, deepslate) score highest
                    weightedSum += refl * (0.35f + 0.65f * distWeight);
                }
            }

            if (hits == 0) return 0.0f;
            float enclosure = (float) hits / REVERB_DIRS.length;
            float score = (weightedSum / REVERB_DIRS.length) * enclosure * reverbGain;
            return clamp(score, 0.0f, 1.0f);
        } catch (Throwable t) {
            return -1.0f;
        }
    }

    private float getBlockValue(Object blockCfg, BlockState state) throws Exception {
        Object res = mGetBlockDefValue.invoke(blockCfg, state);
        return (res instanceof Number n) ? n.floatValue() : 0.0f;
    }

    private boolean getBoolean(Object cfg, Field entryField, boolean fallback) throws Exception {
        Object entry = entryField.get(cfg);
        if (entry == null) return fallback;
        Object val = mConfigEntryGet.invoke(entry);
        return (val instanceof Boolean b) ? b : fallback;
    }

    private float getFloat(Object cfg, Field entryField, float fallback) throws Exception {
        Object entry = entryField.get(cfg);
        if (entry == null) return fallback;
        Object val = mConfigEntryGet.invoke(entry);
        return (val instanceof Number n) ? n.floatValue() : fallback;
    }

    private static Vec3[] buildReverbDirs() {
        double d = 1.0 / Math.sqrt(3.0);
        return new Vec3[]{
                new Vec3(1, 0, 0), new Vec3(-1, 0, 0),
                new Vec3(0, 1, 0), new Vec3(0, -1, 0),
                new Vec3(0, 0, 1), new Vec3(0, 0, -1),
                new Vec3(d, d, d), new Vec3(-d, d, d),
                new Vec3(d, -d, d), new Vec3(-d, -d, d),
                new Vec3(d, d, -d), new Vec3(-d, d, -d),
                new Vec3(d, -d, -d), new Vec3(-d, -d, -d)
        };
    }

    private static float clamp(float v, float min, float max) {
        return Math.max(min, Math.min(max, v));
    }
}
