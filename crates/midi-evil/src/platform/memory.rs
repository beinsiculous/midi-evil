//! What a render holds of the browser worker's memory. Every buffer of a render is made as long as
//! it will be and no longer, so its peak is a count of channels of sound held at once, each by its
//! minutes, and one figure charges them all: the tracks' own sounds, held until they are mixed; the
//! mix; the one track being mixed; each send in use; and a WAV's bytes.

/// What a minute of one channel of sound costs the worker, in mebibytes: 10.99 of 32-bit samples
/// at 48 kHz, and a tenth over, for what the allocator leaves between buffers. Measured in the
/// worker's module, which counts alike in both browsers.
pub(super) const CHANNEL_MEBIBYTES_A_MINUTE: f64 = 12.0;

/// What a minute of the whole mix costs for each sounding track's meter, whose blocks run to the
/// mix's end however short the track: a pair of samples for each of its blocks.
const METER_MEBIBYTES_A_MINUTE: f64 =
    CHANNEL_MEBIBYTES_A_MINUTE * 2.0 / evil_synth::METER_BLOCK_FRAMES as f64;

/// The most the voices a track's render keeps to sound again may hold, with what the allocator
/// leaves between them.
const KEPT_VOICES_MEBIBYTES: f64 = evil_synth::KEPT_VOICES_LIMIT_BYTES as f64 / 1_048_576.0 + 4.0;

/// The worker's own memory before it renders anything.
const WORKER_BASE_MEBIBYTES: f64 = 2.0;

/// A render as its memory is counted, every length in minutes scaled by the sample rate.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RenderMemory {
    sounding_tracks: usize,
    /// Every sounding track's channels, each by the minutes it is held for.
    held_channel_minutes: f64,
    longest_held_channel_minutes: f64,
    /// The most any one track's kept voices come to, in minutes of a channel.
    most_kept_channel_minutes: f64,
    /// The longest track as it is mixed: its delay's ring and its inserts' tails included.
    longest_mixed_minutes: f64,
    /// How far past the longest track the send buses ring.
    pub(super) ring_minutes: f64,
    /// The sends any sounding track feeds.
    pub(super) sends: usize,
    /// Where the range ends, when one is given.
    pub(super) range_minutes: f64,
    /// The minutes of a WAV the range is encoded as; none for sound handed over as it is.
    pub(super) wav_minutes: f64,
}

impl RenderMemory {
    /// Counts a sounding track of `channels` channels, held for `held_minutes` and mixed for
    /// `mixed_minutes`, whose render keeps voices of `kept_minutes` in all to sound again.
    pub(super) fn sound(
        &mut self,
        channels: u8,
        held_minutes: f64,
        mixed_minutes: f64,
        kept_minutes: f64,
    ) {
        let kept = f64::from(channels) * kept_minutes;
        self.most_kept_channel_minutes = self.most_kept_channel_minutes.max(kept);
        let held = f64::from(channels) * held_minutes;
        self.sounding_tracks += 1;
        self.held_channel_minutes += held;
        self.longest_held_channel_minutes = self.longest_held_channel_minutes.max(held);
        self.longest_mixed_minutes = self.longest_mixed_minutes.max(mixed_minutes);
    }

    /// Where the sound ends: the longest track's, and the buses' ring past it.
    pub(super) fn sound_minutes(&self) -> f64 {
        if self.sounding_tracks == 0 {
            return 0.0;
        }
        self.longest_mixed_minutes + self.ring_minutes
    }

    /// The most the worker holds at once, in mebibytes, its request and laid-out events apart.
    pub(super) fn mebibytes(&self) -> f64 {
        let sound_minutes = self.sound_minutes();
        let mix = 2.0 * sound_minutes.max(self.range_minutes);
        // A WAV is written once the tracks are let go, in the room the mixed track had.
        let mixed_track = 2.0 * self.longest_mixed_minutes;
        let sends = 2.0 * self.sends as f64 * sound_minutes;
        let kept_voices = (CHANNEL_MEBIBYTES_A_MINUTE * self.most_kept_channel_minutes)
            .min(KEPT_VOICES_MEBIBYTES);
        // Memory the voices gave back is left over if the mix's first buffer is longer than it:
        // the allocator then grows by the whole buffer, not by what is missing. A shorter buffer
        // is made in it, and less than one is left.
        let left_over = kept_voices.min(CHANNEL_MEBIBYTES_A_MINUTE * self.longest_mixed_minutes);
        let mixing = CHANNEL_MEBIBYTES_A_MINUTE * (mix + mixed_track.max(self.wav_minutes) + sends)
            + left_over;
        // Each track's voices are let go before the mix is made; its own sound is then held twice
        // at most, once as a voice too long to keep.
        let voices = kept_voices + CHANNEL_MEBIBYTES_A_MINUTE * self.longest_held_channel_minutes;
        let held = CHANNEL_MEBIBYTES_A_MINUTE * self.held_channel_minutes;
        let meters = METER_MEBIBYTES_A_MINUTE * self.sounding_tracks as f64 * sound_minutes;
        // The answer's copy of the meters is written where the tracks were held, and past it.
        let answered_meters = (meters - held).max(0.0);
        WORKER_BASE_MEBIBYTES + held + meters + answered_meters + mixing.max(voices)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The memory of `tracks` like tracks of `channels` channels, held and mixed for so long,
    /// which keep no voices.
    fn tracks(tracks: usize, channels: u8, held: f64, mixed: f64) -> RenderMemory {
        let mut memory = RenderMemory::default();
        for _ in 0..tracks {
            memory.sound(channels, held, mixed, 0.0);
        }
        memory
    }

    #[test]
    fn the_model_is_at_or_over_every_render_the_worker_s_module_was_measured_at() {
        let sends = |memory, sends| RenderMemory { sends, ..memory };
        let range = |memory, range_minutes| RenderMemory {
            range_minutes,
            ..memory
        };
        let wav = |memory, wav_minutes| RenderMemory {
            wav_minutes,
            ..memory
        };
        let quiet = tracks(1, 1, 0.01, 0.01);
        let mut beside_short = tracks(400, 1, 0.01, 0.01);
        beside_short.sound(1, 6.0, 6.0, 0.0);
        let mut ringing = sends(tracks(2, 1, 6.0, 6.0), 2);
        ringing.ring_minutes = 1.0;
        for (name, memory, measured) in [
            ("a lead", tracks(1, 1, 5.5, 5.5), 305.9),
            ("a longer lead", tracks(1, 1, 14.0, 14.0), 775.9),
            ("a delay", tracks(1, 1, 14.0, 14.1), 780.7),
            ("a kit", tracks(1, 2, 14.0, 14.0), 931.9),
            ("four leads", tracks(4, 1, 5.5, 5.5), 493.6),
            ("four kits", tracks(4, 2, 5.5, 5.5), 736.9),
            ("a stereo sample", tracks(1, 2, 6.0, 6.0), 399.9),
            ("both sends", sends(tracks(1, 1, 9.0, 9.0), 2), 895.1),
            ("one send", sends(tracks(2, 1, 9.0, 9.1), 1), 806.8),
            ("ringing sends", ringing, 732.1),
            ("a minute's ring", tracks(350, 1, 0.2, 1.2), 967.7),
            ("long releases", tracks(85, 1, 0.85, 0.85), 857.2),
            ("many meters", beside_short, 1900.7),
            ("silence", range(quiet, 30.0), 660.7),
            // Whatever section of it is kept, though all but a minute is cut from it.
            ("a section of silence", range(quiet, 41.0), 902.4),
            ("silence made a WAV", wav(range(quiet, 30.0), 30.0), 990.3),
            ("a WAV", wav(tracks(1, 1, 9.0, 9.0), 9.0), 499.4),
            ("some silence", range(tracks(1, 1, 8.0, 8.0), 12.0), 531.8),
        ] {
            let estimate = memory.mebibytes();
            assert!(estimate >= measured, "{name}: {estimate} < {measured}");
            // And not far over, so a song that fits is not refused.
            assert!(
                estimate <= measured * 1.25,
                "{name}: {estimate} for {measured}"
            );
        }
    }

    #[test]
    fn voices_kept_are_charged_as_held_and_as_left_over() {
        // A track of 128 voices of 51 seconds, none alike, after `beside` tracks of one each.
        let voices = |beside, minutes| {
            let mut memory = tracks(beside, 1, 0.85, 0.85);
            memory.sound(1, minutes, minutes, 128.0 * 0.85);
            memory.mebibytes()
        };
        for (estimate, measured) in [
            // The voices alone are the most of it.
            (voices(0, 1.1), 141.9),
            (voices(40, 1.1), 517.2),
            (voices(80, 1.1), 889.3),
            // What they gave back is left over from buffers longer than it.
            (voices(0, 5.08), 300.1),
            (voices(0, 9.32), 541.9),
            (voices(0, 13.55), 876.8),
            (voices(0, 16.73), 1_051.2),
        ] {
            assert!(estimate >= measured, "{estimate} < {measured}");
            assert!(estimate <= measured * 1.25, "{estimate} for {measured}");
        }
        // Voices of two seconds, all kept: 47 MiB of them left over.
        let mut short = RenderMemory::default();
        short.sound(1, 15.91, 15.91, 128.0 * 2.0 / 60.0);
        assert!(short.mebibytes() >= 922.1, "{}", short.mebibytes());
    }

    #[test]
    fn no_sound_costs_the_range_s_silence_alone() {
        let mut memory = RenderMemory {
            ring_minutes: 1.0,
            ..RenderMemory::default()
        };
        assert_eq!(memory.mebibytes(), WORKER_BASE_MEBIBYTES);
        memory.range_minutes = 10.0;
        assert_eq!(memory.mebibytes(), WORKER_BASE_MEBIBYTES + 240.0);
    }
}
