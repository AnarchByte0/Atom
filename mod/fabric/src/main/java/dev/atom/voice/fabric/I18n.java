package dev.atom.voice.fabric;

import net.minecraft.locale.Language;

/** UI translation: the Ukrainian source text is the key; assets/atom/lang/*.json supply the text per game language.
 *  Vanilla LanguageManager loads [en_us, selected] in order, so en_us.json is the fallback base for every language. */
public final class I18n {
    private I18n() {}

    public static String tr(String key) {
        return Language.getInstance().getOrDefault(key);
    }
}
