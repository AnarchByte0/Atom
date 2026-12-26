package dev.atom.voice.fabric;

import net.minecraft.locale.Language;

/** UI translation: the Ukrainian source text is the key; assets/atom/lang/{en_us,uk_ua}.json supply the text per game language. */
public final class I18n {
    private I18n() {}

    public static String tr(String key) {
        return Language.getInstance().getOrDefault(key);
    }
}
