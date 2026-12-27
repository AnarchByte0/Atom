package dev.atom.voice.api;

import java.util.UUID;

/**
 * Custom 3D positional audio source registered by third-party addons (radios, discs, speakers).
 */
public record AtomAudioSource(
        UUID id,
        String category,
        double x,
        double y,
        double z,
        float maxDistance,
        boolean looping
) {}
