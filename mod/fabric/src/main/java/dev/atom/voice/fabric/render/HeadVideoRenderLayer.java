package dev.atom.voice.fabric.render;

import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.math.Axis;
import dev.atom.voice.config.AtomConfig;
import dev.atom.voice.fabric.AtomFabricMod;
import dev.atom.voice.fabric.compat.McCompat;
import net.minecraft.client.Minecraft;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.renderer.SubmitNodeCollector;
import net.minecraft.client.renderer.entity.RenderLayerParent;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.client.renderer.entity.state.AvatarRenderState;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.resources.Identifier;

/**
 * Native 3D Minecraft 26.3 RenderLayer rendering player video frames directly above avatars' heads.
 * Respects all live settings from `AtomVideoEditorScreen`: tracking mode, X/Y offset, scale,
 * aspect ratio, mirroring, opacity, border style, and voice-active glow tint.
 */
public final class HeadVideoRenderLayer extends RenderLayer<AvatarRenderState, PlayerModel> {
    public static final Identifier VIDEO_FRAME_TEXTURE =
            Identifier.fromNamespaceAndPath("atom", "textures/gui/video_frame.png");
    private static final Identifier SOLID_WHITE_TEXTURE =
            Identifier.fromNamespaceAndPath("atom", "dynamic/solid_white");
    private static volatile boolean whiteTexRegistered = false;
    private static final java.util.concurrent.atomic.AtomicLong LAST_ERROR_LOG_MS =
            new java.util.concurrent.atomic.AtomicLong(0L);
    public static volatile boolean inGuiPreview = false;
    private static final int FULL_BRIGHT = 0x00F000F0;

    private static void ensureWhiteTexture() {
        if (whiteTexRegistered) return;
        whiteTexRegistered = true;
        McCompat.DynTex tex = McCompat.createDynamicTexture("atom_solid_white", SOLID_WHITE_TEXTURE, 1, 1);
        NativeImage img = tex.pixels();
        if (img != null) {
            img.setPixelABGR(0, 0, 0xFFFFFFFF);
            tex.upload();
        }
    }

    public HeadVideoRenderLayer(RenderLayerParent<AvatarRenderState, PlayerModel> parent) {
        super(parent);
    }

    @Override
    public void submit(
            PoseStack poseStack,
            SubmitNodeCollector collector,
            int packedLight,
            AvatarRenderState state,
            float yRot,
            float xRot
    ) {
        try {
            AtomFabricMod mod = AtomFabricMod.get();
            if (mod == null || mod.client() == null) return;
            if (!inGuiPreview && !mod.isVideoSupportedOnServer()) return;
            AtomConfig cfg = mod.config();
            Minecraft mc = Minecraft.getInstance();
            boolean isSelf = mc.player != null && state.id == mc.player.getId();
            final Identifier videoTex;
            if (isSelf) {
                if (!cfg.videoEnabled && !mod.client().hud.cameraEnabled) return;
                if (!inGuiPreview && !cfg.showOwnVideoInThirdPerson) return;
                if (!inGuiPreview && !mod.webcam().isLive()) return;
                videoTex = mod.webcam().activeTexture();
            } else {
                if (mod.isEntityVideoHidden(state.id)) return;
                Identifier remote = mod.remoteVideo().textureForEntity(state.id);
                if (remote == null) return;
                videoTex = remote;
            }
            if (!inGuiPreview && cfg.hideVideoWhenSneaking && state.isCrouching) return;

            double maxDistSq = (double) cfg.videoMaxDistance * (double) cfg.videoMaxDistance;
            if (!isSelf && state.distanceToCameraSq > maxDistSq) return;

            // Smooth distance-based shrinking (1.0x -> 0.45x) and fade-out (1.0 -> 0.0)
            // over the outer 40% of videoMaxDistance so far players never pop abruptly.
            float distScale = 1.0f;
            float distAlpha = 1.0f;
            if (!isSelf && !inGuiPreview && cfg.videoMaxDistance > 0.5f) {
                float dist = (float) Math.sqrt(Math.max(0.0, state.distanceToCameraSq));
                float ratio = dist / cfg.videoMaxDistance;
                if (ratio > 0.60f) {
                    float t = Math.max(0.0f, Math.min(1.0f, (ratio - 0.60f) / 0.40f));
                    float s = t * t * (3.0f - 2.0f * t);
                    distScale = 1.0f - 0.55f * s;
                    distAlpha = 1.0f - s;
                }
            }

            poseStack.pushPose();

            float halfH = 0.36f * cfg.videoScale * distScale;
            float halfW = halfH * cfg.videoAspectRatio.ratio();

            // In Minecraft entity model space, +Y points DOWN, so negative Y moves UP above the head.
            // Bottom-anchor the frame above the head/nametag so scaling grows upward cleanly.
            float lift = -(0.50f + cfg.videoHeightOffset + halfH);
            float ox = cfg.videoOffsetX;
            switch (cfg.videoTrackMode) {
                case FOLLOW_HEAD -> {
                    this.getParentModel().head.translateAndRotate(poseStack);
                    poseStack.translate(ox, lift, 0.0f);
                }
                case FOLLOW_BODY -> {
                    float crouchShift = state.isCrouching ? 0.22f : 0.0f;
                    poseStack.translate(ox, lift + crouchShift, 0.0f);
                }
                case BILLBOARD -> {
                    float crouchShift = state.isCrouching ? 0.22f : 0.0f;
                    poseStack.translate(ox, lift + crouchShift, 0.0f);
                    // Cancel LivingEntityRenderer's scale(-1, -1, 1) first so axes are upright
                    McCompat.rotateAxis(poseStack, Axis.ZP, 180.0f);
                    if (!inGuiPreview) {
                        // Cancel entity body yaw rotation to return to world space
                        McCompat.rotateAxis(poseStack, Axis.YP, state.bodyRot - 180.0f);
                        // Align parallel to the active camera (exact billboard like vanilla nametags)
                        if (mc.gameRenderer != null && mc.gameRenderer.mainCamera() != null) {
                            poseStack.rotateAround(mc.gameRenderer.mainCamera().rotation(), 0.0f, 0.0f, 0.0f);
                        }
                    }
                }
            }

            // Flip upright for non-billboard modes (entity space Y is inverted)
            if (cfg.videoTrackMode != AtomConfig.VideoTrackMode.BILLBOARD) {
                McCompat.rotateAxis(poseStack, Axis.ZP, 180.0f);
            }
            int alpha = Math.max(0, Math.min(255, Math.round(cfg.videoOpacity * distAlpha * 255.0f)));

            boolean muted = mod.client().hud.micMuted || mod.client().hud.deafened;
            boolean showMuted = isSelf && muted;
            boolean speaking = cfg.videoVoiceGlow && (isSelf ? (!muted && mod.isSpeaking()) : mod.isEntitySpeaking(state.id));
            int rgb = 0x00FFFFFF;
            if (cfg.videoVoiceGlow) {
                if (speaking) {
                    rgb = 0x00DCFFDC; // subtle emerald live glow
                } else if (showMuted) {
                    rgb = 0x00FFCCCC; // subtle redstone muted tint (self only)
                }
            }
            final int frameTint = (alpha << 24) | rgb;

            // True 3D border backing quad (distinct Vanilla vs Minimal styles)
            if (cfg.videoBorderStyle != AtomConfig.VideoBorderStyle.NONE) {
                ensureWhiteTexture();
                float pad = cfg.videoBorderStyle == AtomConfig.VideoBorderStyle.VANILLA ? 0.032f : 0.014f;
                float bw = halfW + pad;
                float bh = halfH + pad;
                int borderRgb;
                float borderAlphaFactor;
                if (cfg.videoBorderStyle == AtomConfig.VideoBorderStyle.VANILLA) {
                    borderAlphaFactor = 1.0f;
                    borderRgb = showMuted ? 0x00CC3333 : (speaking ? 0x0033EE66 : 0x001A1A1A);
                } else {
                    borderAlphaFactor = speaking ? 0.80f : 0.60f;
                    borderRgb = speaking ? 0x0044FF77 : 0x00FFFFFF;
                }
                int bAlpha = Math.max(0, Math.min(255, Math.round(alpha * borderAlphaFactor)));
                final int borderTint = (bAlpha << 24) | borderRgb;
                collector.submitCustomGeometry(
                        poseStack,
                        McCompat.entityVideoRenderType(SOLID_WHITE_TEXTURE),
                        (pose, vc) -> {
                            // Front backing (slightly behind front video face)
                            vc.addVertex(pose, -bw, -bh, -0.002f).setColor(borderTint).setUv(0, 1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, 1);
                            vc.addVertex(pose,  bw, -bh, -0.002f).setColor(borderTint).setUv(1, 1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, 1);
                            vc.addVertex(pose,  bw,  bh, -0.002f).setColor(borderTint).setUv(1, 0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, 1);
                            vc.addVertex(pose, -bw,  bh, -0.002f).setColor(borderTint).setUv(0, 0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, 1);

                            // Back backing (slightly behind back video face)
                            vc.addVertex(pose,  bw, -bh,  0.002f).setColor(borderTint).setUv(0, 1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, -1);
                            vc.addVertex(pose, -bw, -bh,  0.002f).setColor(borderTint).setUv(1, 1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, -1);
                            vc.addVertex(pose, -bw,  bh,  0.002f).setColor(borderTint).setUv(1, 0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, -1);
                            vc.addVertex(pose,  bw,  bh,  0.002f).setColor(borderTint).setUv(0, 0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0, 0, -1);
                        }
                );
            }

            final float u0 = cfg.videoMirrored ? 1.0f : 0.0f;
            final float u1 = cfg.videoMirrored ? 0.0f : 1.0f;

            // Trim UV slightly inward when border style is NONE
            final float inset = cfg.videoBorderStyle == AtomConfig.VideoBorderStyle.NONE ? 0.06f : 0.0f;
            final float v0 = inset;
            final float v1 = 1.0f - inset;
            final float fu0 = u0 == 0.0f ? inset : 1.0f - inset;
            final float fu1 = u1 == 1.0f ? 1.0f - inset : inset;

            final var videoRenderType = McCompat.entityVideoRenderType(videoTex);

            collector.submitCustomGeometry(
                    poseStack,
                    videoRenderType,
                    (pose, vc) -> {
                        // Front face
                        vc.addVertex(pose, -halfW, -halfH, 0.0f).setColor(frameTint).setUv(fu0, v1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, 1.0f);
                        vc.addVertex(pose,  halfW, -halfH, 0.0f).setColor(frameTint).setUv(fu1, v1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, 1.0f);
                        vc.addVertex(pose,  halfW,  halfH, 0.0f).setColor(frameTint).setUv(fu1, v0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, 1.0f);
                        vc.addVertex(pose, -halfW,  halfH, 0.0f).setColor(frameTint).setUv(fu0, v0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, 1.0f);

                        // Back face
                        vc.addVertex(pose,  halfW, -halfH, 0.0f).setColor(frameTint).setUv(fu0, v1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, -1.0f);
                        vc.addVertex(pose, -halfW, -halfH, 0.0f).setColor(frameTint).setUv(fu1, v1).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, -1.0f);
                        vc.addVertex(pose, -halfW,  halfH, 0.0f).setColor(frameTint).setUv(fu1, v0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, -1.0f);
                        vc.addVertex(pose,  halfW,  halfH, 0.0f).setColor(frameTint).setUv(fu0, v0).setOverlay(OverlayTexture.NO_OVERLAY).setLight(FULL_BRIGHT).setNormal(pose, 0.0f, 0.0f, -1.0f);
                    }
            );

            poseStack.popPose();
        } catch (Throwable t) {
            long nowMs = System.currentTimeMillis();
            long lastLog = LAST_ERROR_LOG_MS.get();
            if (nowMs - lastLog >= 5000L && LAST_ERROR_LOG_MS.compareAndSet(lastLog, nowMs)) {
                System.out.println("[Atom] HeadVideoRenderLayer error: " + t);
            }
        }
    }
}
