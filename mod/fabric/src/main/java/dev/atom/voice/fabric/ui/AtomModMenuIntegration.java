package dev.atom.voice.fabric.ui;

import com.terraformersmc.modmenu.api.ConfigScreenFactory;
import com.terraformersmc.modmenu.api.ModMenuApi;

/**
 * Integrates AtomScreen into Mod Menu's Configure button.
 */
public final class AtomModMenuIntegration implements ModMenuApi {
    @Override
    public ConfigScreenFactory<?> getModConfigScreenFactory() {
        return AtomScreen::new;
    }
}
