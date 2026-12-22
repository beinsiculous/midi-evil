// What the page estimates a render to hold of its worker's memory, as
// crates/midi-evil/src/platform/memory.rs makes it: the rows find the most a page admits by it.
// The two are written apart and nothing but the rows compares them: should they part, a row's
// most admitted song is refused or its next one played.

export const CHANNEL_MEBIBYTES_A_MINUTE = 12;
const METER_MEBIBYTES_A_MINUTE = (CHANNEL_MEBIBYTES_A_MINUTE * 2) / 64;
const KEPT_VOICES_MEBIBYTES = 132;
const WORKER_BASE_MEBIBYTES = 2;

// The mebibytes of a render of `tracks`, groups of `count` tracks alike of `channels` channels, each
// held for `heldMinutes` until it is mixed and mixed for `mixedMinutes`, whose render keeps voices
// of `keptMinutes` in all to sound again, and `wavMinutes` of it made a WAV of; its request and its laid-out events apart. No row's song has a send or a range
// past its end.
export function soundMebibytes(tracks, { wavMinutes = 0 } = {}) {
  const held = tracks.map(({ count = 1, channels = 1, heldMinutes }) => CHANNEL_MEBIBYTES_A_MINUTE * count * channels * heldMinutes);
  const heldMebibytes = held.reduce((sum, mebibytes) => sum + mebibytes, 0);
  const longestHeld = Math.max(...tracks.map(({ channels = 1, heldMinutes }) => CHANNEL_MEBIBYTES_A_MINUTE * channels * heldMinutes));
  const mixedMinutes = Math.max(...tracks.map((track) => track.mixedMinutes ?? track.heldMinutes));
  const sounding = tracks.reduce((sum, { count = 1 }) => sum + count, 0);
  const meters = METER_MEBIBYTES_A_MINUTE * sounding * mixedMinutes;
  const mostKept = Math.max(...tracks.map(({ channels = 1, keptMinutes = 0 }) => CHANNEL_MEBIBYTES_A_MINUTE * channels * keptMinutes));
  const keptVoices = Math.min(mostKept, KEPT_VOICES_MEBIBYTES);
  const leftOver = Math.min(keptVoices, CHANNEL_MEBIBYTES_A_MINUTE * mixedMinutes);
  const mixing = leftOver + CHANNEL_MEBIBYTES_A_MINUTE * (2 * mixedMinutes + Math.max(2 * mixedMinutes, wavMinutes));
  return WORKER_BASE_MEBIBYTES + heldMebibytes + meters + Math.max(meters - heldMebibytes, 0)
    + Math.max(mixing, keptVoices + longestHeld);
}
