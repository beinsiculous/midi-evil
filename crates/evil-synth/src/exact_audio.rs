//! Samples as a file's text holds them exactly: each 32-bit value's own bytes, least significant
//! first, in base64 with its padding.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const NOT_A_LETTER: u8 = 0xff;
const VALUES: [u8; 256] = {
    let mut values = [NOT_A_LETTER; 256];
    let mut place = 0;
    while place < LETTERS.len() {
        values[LETTERS[place] as usize] = place as u8;
        place += 1;
    }
    values
};

/// The page's application is built for its size, where a loop over these four would stay a loop.
#[inline(always)]
fn four_letters([first, second, third]: [u8; 3]) -> [u8; 4] {
    let bits = u32::from_be_bytes([0, first, second, third]) as usize;
    [
        LETTERS[bits >> 18 & 63],
        LETTERS[bits >> 12 & 63],
        LETTERS[bits >> 6 & 63],
        LETTERS[bits & 63],
    ]
}

/// How many letters `samples` samples are written in.
pub fn text_bytes(samples: usize) -> usize {
    (samples * size_of::<f32>()).div_ceil(3) * 4
}

/// Adds the letters of `samples` to `text`.
pub fn write(samples: &[f32], text: &mut Vec<u8>) {
    text.reserve(text_bytes(samples.len()));
    for piece in samples.chunks(SAMPLES_IN_A_PIECE) {
        write_a_piece(piece, text);
    }
}

/// How much is written or read by one call. A browser makes a function fast once it has been called
/// often, and not in the middle of a call: read whole, a long sample would hold a page for longer.
/// It is a whole number of threes of bytes, so only the last piece is padded.
const SAMPLES_IN_A_PIECE: usize = 3 * 256;

#[inline(never)]
fn write_a_piece(piece: &[f32], text: &mut Vec<u8>) {
    let start = text.len();
    text.resize(start + text_bytes(piece.len()), b'=');
    let (whole, rest) = piece.as_chunks::<3>();
    let (sixteens, last) = text[start..].split_at_mut(whole.len() * 16);
    for ([first, second, third], sixteen) in whole.iter().zip(sixteens.as_chunks_mut::<16>().0) {
        let bytes = [first, second, third].map(|sample| sample.to_le_bytes());
        let bytes = bytes.as_flattened();
        let fours = [
            four_letters([bytes[0], bytes[1], bytes[2]]),
            four_letters([bytes[3], bytes[4], bytes[5]]),
            four_letters([bytes[6], bytes[7], bytes[8]]),
            four_letters([bytes[9], bytes[10], bytes[11]]),
        ];
        sixteen.copy_from_slice(fours.as_flattened());
    }
    let rest: Vec<u8> = rest.iter().flat_map(|value| value.to_le_bytes()).collect();
    for (bytes, four) in rest.chunks(3).zip(last.as_chunks_mut::<4>().0) {
        let mut three = [0; 3];
        three[..bytes.len()].copy_from_slice(bytes);
        four[..=bytes.len()].copy_from_slice(&four_letters(three)[..=bytes.len()]);
    }
}

/// How many samples a text of this many letters holds, before any of it is read.
pub fn samples_in(text: &str) -> usize {
    text.len() / 4 * 3 / size_of::<f32>()
}

/// The samples a text holds; `None` where it is not one `write` could have written.
pub fn read(text: &str) -> Option<Vec<f32>> {
    let text = text.as_bytes();
    let letters = text.trim_ascii_end();
    let padding = letters
        .iter()
        .rev()
        .take_while(|letter| **letter == b'=')
        .count();
    let (letters, ends) = letters.split_at(letters.len() - padding);
    if !text.len().is_multiple_of(4) || padding > 2 || letters.len() + ends.len() != text.len() {
        return None;
    }
    let mut samples = Vec::with_capacity(letters.len() * 3 / 4 / size_of::<f32>());
    let whole = letters
        .chunks(text_bytes(SAMPLES_IN_A_PIECE))
        .all(|piece| read_a_piece(piece, &mut samples).is_some());
    whole.then_some(samples)
}

/// The three bytes of four letters. No letter's value has either of the two highest bits, which
/// what is no letter has, and `refused` gathers.
#[inline(always)]
fn three_bytes(four: [u8; 4], refused: &mut u8) -> [u8; 3] {
    let [first, second, third, fourth] = four;
    let first = VALUES[usize::from(first)];
    let second = VALUES[usize::from(second)];
    let third = VALUES[usize::from(third)];
    let fourth = VALUES[usize::from(fourth)];
    *refused |= first | second | third | fourth;
    [
        first << 2 | second >> 4,
        second << 4 | third >> 2,
        third << 6 | fourth,
    ]
}

#[inline(never)]
fn read_a_piece(letters: &[u8], samples: &mut Vec<f32>) -> Option<()> {
    let mut refused = 0;
    // Sixteen letters are three whole samples.
    let (sixteens, rest) = letters.as_chunks::<16>();
    for sixteen in sixteens {
        let (fours, _) = sixteen.as_chunks::<4>();
        let first = three_bytes(fours[0], &mut refused);
        let second = three_bytes(fours[1], &mut refused);
        let third = three_bytes(fours[2], &mut refused);
        let fourth = three_bytes(fours[3], &mut refused);
        samples.extend_from_slice(&[
            f32::from_le_bytes([first[0], first[1], first[2], second[0]]),
            f32::from_le_bytes([second[1], second[2], third[0], third[1]]),
            f32::from_le_bytes([third[2], fourth[0], fourth[1], fourth[2]]),
        ]);
    }
    let mut bytes = Vec::new();
    for letters in rest.chunks(4) {
        let mut four = [LETTERS[0]; 4];
        four[..letters.len()].copy_from_slice(letters);
        let three = three_bytes(four, &mut refused);
        let (whole, left_over) = three.split_at(letters.len() * 3 / 4);
        if left_over.iter().any(|byte| *byte != 0) {
            return None;
        }
        bytes.extend_from_slice(whole);
    }
    let (last, cut_short) = bytes.as_chunks();
    samples.extend(last.iter().map(|sample| f32::from_le_bytes(*sample)));
    (refused < 64 && cut_short.is_empty()).then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(samples: &[f32]) -> String {
        let mut text = Vec::new();
        write(samples, &mut text);
        String::from_utf8(text).unwrap()
    }

    #[test]
    fn every_value_comes_back_to_the_bit_at_every_length() {
        let values = [
            0.0,
            -0.0,
            1.0,
            -0.1,
            f32::MIN_POSITIVE / 3.0,
            f32::MAX,
            core::f32::consts::PI,
        ];
        for length in (0..20).chain(760..780).chain([1_536, 1_537]) {
            let samples: Vec<f32> = values.iter().copied().cycle().take(length).collect();
            let text = written(&samples);
            assert_eq!(text.len(), text_bytes(length), "{length}");
            assert_eq!(samples_in(&text), (text.len() / 4 * 3) / 4, "{length}");
            let bits = |samples: &[f32]| -> Vec<u32> {
                samples.iter().map(|sample| sample.to_bits()).collect()
            };
            assert_eq!(bits(&read(&text).unwrap()), bits(&samples), "{length}");
        }
        assert_eq!(written(&[1.0]), "AACAPw==", "base64 as others write it");
    }

    #[test]
    fn a_text_that_holds_no_whole_samples_is_refused() {
        for text in [
            "AACAPw=",
            "AACAPw",
            "AACA",
            "AACAP===",
            "AACAPx==",
            "AAC Pw==",
            "AACA\u{e9}==",
            "AACAPw==\n\n\n\n",
            "====",
        ] {
            assert_eq!(read(text), None, "{text:?}");
        }
    }
}
