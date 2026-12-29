package dev.atom.voice.fabric.compat;

import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.math.Axis;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.GuiPipeline;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.social.EntityPortraitWidget;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.ExternalTextureProvider;
import net.minecraft.client.renderer.texture.TextureResources;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

import java.lang.foreign.MemorySegment;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

/**
 * Minecraft 26.4 / 26.4.1 compatibility shim.
 */
public final class McCompat {
    private McCompat() {}

    private static volatile boolean nativeImgPtrResolved = false;
    private static Field nativeImgPixelsField;
    private static Method nativeImgGetPointerMethod;

    /**
     * Zero-copy bulk upload from an off-heap ABGR `MemorySegment` straight into `NativeImage`'s
     * native pixel buffer. Returns `false` if unavailable so callers can fall back cleanly.
     */
    public static boolean copyAbgrToNativeImage(NativeImage img, MemorySegment src, int byteLen) {
        if (img == null || src == null || byteLen <= 0) return false;
        try {
            if (!nativeImgPtrResolved) {
                synchronized (McCompat.class) {
                    if (!nativeImgPtrResolved) {
                        try {
                            Method m = NativeImage.class.getMethod("getPointer");
                            if (m.getReturnType() == long.class) {
                                nativeImgGetPointerMethod = m;
                            }
                        } catch (Throwable ignored) {}
                        if (nativeImgGetPointerMethod == null) {
                            try {
                                Field f = NativeImage.class.getDeclaredField("pixels");
                                if (f.getType() == long.class) {
                                    f.setAccessible(true);
                                    nativeImgPixelsField = f;
                                }
                            } catch (Throwable ignored) {}
                        }
                        nativeImgPtrResolved = true;
                    }
                }
            }
            long ptr = 0L;
            if (nativeImgGetPointerMethod != null) {
                ptr = (long) nativeImgGetPointerMethod.invoke(img);
            } else if (nativeImgPixelsField != null) {
                ptr = nativeImgPixelsField.getLong(img);
            }
            if (ptr == 0L) return false;
            MemorySegment dst = MemorySegment.ofAddress(ptr).reinterpret(byteLen);
            MemorySegment.copy(src, 0L, dst, 0L, byteLen);
            return true;
        } catch (Throwable ignored) {
            return false;
        }
    }

    public static final int KEY_LWIN_CODE = 343;
    public static final int KEY_RWIN_CODE = 347;

    public static InputConstants.Type keyTypeKeyboard() {
        return InputConstants.Type.KEYBOARD;
    }

    public static boolean isKeyDown(int code) {
        return code > 0 && InputConstants.isKeyDown(code);
    }

    public static boolean isMouseButtonDown(Minecraft mc, int button) {
        return false;
    }

    public static void blitTextured(
            GuiGraphicsExtractor g, Identifier tex,
            int x, int y, float u, float v,
            int w, int h, int rw, int rh, int tw, int th, int color
    ) {
        g.blit(GuiPipeline.TEXTURED, tex, x, y, u, v, w, h, rw, rh, tw, th, color);
    }

    public static RenderType entityVideoRenderType(Identifier tex) {
        return RenderTypes.entityTranslucentCull(tex);
    }

    public static void rotateAxis(PoseStack poseStack, Axis axis, float degrees) {
        poseStack.rotateDegrees(axis, degrees);
    }

    public static void extractEntityPreview(
            GuiGraphicsExtractor g,
            int x1, int y1, int x2, int y2,
            int scale, float yOffset, float mouseX, float mouseY, LocalPlayer player
    ) {
        // 26.4.1 removed InventoryScreen.extractEntityInInventoryFollowsMouse; vanilla
        // moved the same helper to EntityPortraitWidget (scale/yOffset semantics carry
        // over 1:1, and it reads the mouse position from the extractor itself).
        EntityPortraitWidget.extractEntityInInventoryFollowsMouse(
                g, x1, y1, x2, y2, (float) scale, yOffset, player);
    }

    public interface DynTex {
        NativeImage pixels();
        void upload();
        void close();
    }

    public static DynTex createDynamicTexture(String label, Identifier id, int w, int h) {
        NativeImage img = new NativeImage(w, h, false);
        return new DynTex() {
            private TextureResources current;

            @Override
            public NativeImage pixels() {
                return img;
            }

            @Override
            public void upload() {
                try {
                    if (current == null) {
                        // One-time GPU allocation. from2dImage reads img but neither
                        // retains nor closes it, so img stays owned by this DynTex.
                        current = TextureResources.from2dImage(() -> label, img);
                        Minecraft.getInstance().getTextureManager().registerProvider(
                                id, new ExternalTextureProvider(current));
                    } else {
                        // In-place update of the existing GPU texture (its usage flags
                        // include COPY_DST). The previous implementation recreated the
                        // GPU texture every frame and leaked the NativeImage copy,
                        // because from2dImage does not close its input either.
                        img.writeToGpuTexture(
                                RenderSystem.getDevice().createCommandEncoder(), current.texture());
                    }
                } catch (Throwable ignored) {}
            }

            @Override
            public void close() {
                try {
                    if (current != null) {
                        current.close();
                        current = null;
                    }
                } catch (Throwable ignored) {}
                try {
                    img.close();
                } catch (Throwable ignored) {}
            }
        };
    }

    public static HudElement wrapHud(java.util.function.Consumer<GuiGraphicsExtractor> renderer) {
        return renderer::accept;
    }

    public abstract static class AtomBaseScreen extends Screen {
        protected AtomBaseScreen(Component title) {
            super(title);
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor g) {
            renderAtom(g, g.mouseX(), g.mouseY(), g.partialTicks());
        }

        protected final void renderAtomSuper(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            super.extractRenderState(g);
        }

        protected abstract void renderAtom(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);
    }

    public abstract static class AtomBaseWidget extends AbstractWidget {
        protected AtomBaseWidget(int x, int y, int w, int h, Component message) {
            super(x, y, w, h, message);
        }

        @Override
        protected void extractWidgetRenderState(GuiGraphicsExtractor g) {
            renderAtomWidget(g, g.mouseX(), g.mouseY(), g.partialTicks());
        }

        protected abstract void renderAtomWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);
    }
}
