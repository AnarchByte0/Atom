package dev.atom.voice.neoforge;

import dev.atom.voice.neoforge.net.AtomNeoForgePayloads;
import net.neoforged.api.distmarker.Dist;
import net.neoforged.bus.api.IEventBus;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;
import net.neoforged.neoforge.network.event.RegisterPayloadHandlersEvent;

/**
 * Pure client NeoForge 26.3 entrypoint for Atom.
 * Server SFU, key distribution, and groups live in the unified `mod/server` module.
 */
@Mod(value = AtomNeoForgeMod.MOD_ID, dist = Dist.CLIENT)
public final class AtomNeoForgeMod {
    public static final String MOD_ID = "atom";
    private final AtomNeoForgeClient client;

    public AtomNeoForgeMod(IEventBus modEventBus) {
        this.client = new AtomNeoForgeClient(FMLPaths.GAMEDIR.get());
        modEventBus.addListener(this::registerPayloads);
    }

    private void registerPayloads(RegisterPayloadHandlersEvent event) {
        AtomNeoForgePayloads.register(
                event,
                (hello, ctx) -> {},
                (action, ctx) -> {},
                (init, ctx) -> ctx.enqueueWork(() -> client.onSessionInit(init)),
                (pk, ctx) -> ctx.enqueueWork(() -> client.onPeerKey(pk)),
                (sync, ctx) -> ctx.enqueueWork(() -> client.onGroupSync(sync))
        );
    }

    public AtomNeoForgeClient client() {
        return client;
    }
}
