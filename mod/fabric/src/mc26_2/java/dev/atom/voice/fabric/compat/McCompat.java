package dev.atom.voice.fabric.compat;

import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.math.Axis;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.client.renderer.rendertype.RenderType;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

import java.lang.foreign.MemorySegment;
import java.lang.reflect.Field;
import java.lang.reflect.Method;

/**
 * Minecraft 26.2 compatibility shim.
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
        return InputConstants.Type.KEYSYM;
    }

    public static boolean isKeyDown(int code) {
        return code > 0 && InputConstants.isKeyDown(Minecraft.getInstance().getWindow(), code);
    }

    public static boolean isMouseButtonDown(Minecraft mc, int button) {
        return switch (button) {
            case InputConstants.MOUSE_BUTTON_LEFT -> mc.mouseHandler.isLeftPressed();
            case InputConstants.MOUSE_BUTTON_RIGHT -> mc.mouseHandler.isRightPressed();
            case InputConstants.MOUSE_BUTTON_MIDDLE -> mc.mouseHandler.isMiddlePressed();
            default -> false;
        };
    }

    public static void blitTextured(
            GuiGraphicsExtractor g, Identifier tex,
            int x, int y, float u, float v,
            int w, int h, int rw, int rh, int tw, int th, int color
    ) {
        g.blit(RenderPipelines.GUI_TEXTURED, tex, x, y, u, v, w, h, rw, rh, tw, th, color);
    }

    public static RenderType entityVideoRenderType(Identifier tex) {
        return RenderTypes.entityTranslucent(tex);
    }

    /** Multi-sampler YUV420p hook matching `atom_video_yuv.{vsh,fsh}` (falls back to RGBA entity layer). */
    public static RenderType entityVideoYuvRenderType(Identifier texY, Identifier texU, Identifier texV) {
        return entityVideoRenderType(texY);
    }

    public static void rotateAxis(PoseStack poseStack, Axis axis, float degrees) {
        poseStack.mulPose(axis.rotationDegrees(degrees));
    }

    public static void extractEntityPreview(
            GuiGraphicsExtractor g,
            int x1, int y1, int x2, int y2,
            int scale, float yOffset, float mouseX, float mouseY, LocalPlayer player
    ) {
        InventoryScreen.extractEntityInInventoryFollowsMouse(
                g, x1, y1, x2, y2, scale, yOffset, mouseX, mouseY, player
        );
    }

    public interface DynTex {
        NativeImage pixels();
        void upload();
        void close();
    }

    public static DynTex createDynamicTexture(String label, Identifier id, int w, int h) {
        DynamicTexture tex = new DynamicTexture(label, w, h, false);
        Minecraft.getInstance().getTextureManager().register(id, tex);
        return new DynTex() {
            @Override public NativeImage pixels() { return tex.getPixels(); }
            @Override public void upload() { tex.upload(); }
            @Override public void close() { tex.close(); }
        };
    }

    public static HudElement wrapHud(java.util.function.Consumer<GuiGraphicsExtractor> renderer) {
        return (g, deltaTracker) -> renderer.accept(g);
    }

    public abstract static class AtomBaseScreen extends Screen {
        protected AtomBaseScreen(Component title) {
            super(title);
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            renderAtom(g, mouseX, mouseY, partialTick);
        }

        protected final void renderAtomSuper(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            super.extractRenderState(g, mouseX, mouseY, partialTick);
        }

        protected abstract void renderAtom(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);
    }

    public abstract static class AtomBaseWidget extends AbstractWidget {
        protected AtomBaseWidget(int x, int y, int w, int h, Component message) {
            super(x, y, w, h, message);
        }

        @Override
        protected void extractWidgetRenderState(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick) {
            renderAtomWidget(g, mouseX, mouseY, partialTick);
        }

        protected abstract void renderAtomWidget(GuiGraphicsExtractor g, int mouseX, int mouseY, float partialTick);
    }
}
