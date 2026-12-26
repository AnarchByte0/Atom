package dev.atom.voice.render;

import java.util.List;

/**
 * Minecraft 26.1+ Vulkan / Blaze3D head-video renderer contract.
 * Uploads planar YUV420 frames into a persistently mapped staging ring buffer and draws all
 * visible player quads in a single instanced draw call (circular mask + pulsing voice ring).
 */
public final class VulkanHeadVideoRenderer {
    public record InstancedHeadQuad(
            int playerId,
            int textureSlotIndex,
            float worldX,
            float worldY,
            float worldZ,
            float sizeBlocks,
            float voiceLevel,
            float alpha
    ) {}

    /**
     * Estimates how many screen pixels tall a player's video quad occupies for Screen-Space Scaling.
     */
    public static int estimateScreenPx(double distanceBlocks, double quadSizeBlocks, int viewportHeightPx, double fovDeg) {
        if (distanceBlocks <= 0.1) {
            return viewportHeightPx;
        }
        double halfFovRad = Math.toRadians(fovDeg * 0.5);
        double frustumHeightAtDist = 2.0 * distanceBlocks * Math.tan(halfFovRad);
        int px = (int) Math.round((quadSizeBlocks / frustumHeightAtDist) * viewportHeightPx);
        return Math.max(0, Math.min(viewportHeightPx, px));
    }

    public void submitFrame(List<InstancedHeadQuad> quads) {
        // Bound to Minecraft 26.1+ Blaze3D CommandEncoder / Vulkan descriptor array in loader adapters.
    }
}
