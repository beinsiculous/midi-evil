//! The name a project is offered under where a place is asked for or a download is made: made safe
//! for every system a browser runs on before the browser sees it. Pure, and needing nothing beyond
//! the standard library, so the wasm tests compile this same file and hold it to its table there.

/// The extensions a project is opened from.
pub const PROJECT_KINDS: [&str; 2] = ["evil", "rmp"];

/// The most characters, and the most bytes, a stem keeps.
const MOST_CHARACTERS: usize = 100;
const MOST_BYTES: usize = 200;

/// The names Windows keeps for its devices, whatever their case.
const DEVICE_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// The stem a project named `name` is offered under, and `.evil`, since what is written is the
/// `.evil` form whatever the name the project was opened under: `song.rmp` is offered as
/// `song.evil`, and a name that is nothing once cleaned as `Untitled.evil`.
pub fn project_file_name(name: &str) -> String {
    format!("{}.evil", clean_stem(stem_of(name)))
}

/// The one extension a drum bank has.
const BANK_KINDS: [&str; 1] = ["evilkit"];

/// The name a drum bank named `name` is offered under.
pub fn bank_file_name(name: &str) -> String {
    format!(
        "{}.{}",
        clean_stem(stem_without(name, &BANK_KINDS)),
        BANK_KINDS[0]
    )
}

/// The name a pad named `name` is offered under as a WAV.
pub fn pad_file_name(name: &str) -> String {
    if name.trim().is_empty() {
        return "pad.wav".to_owned();
    }
    format!("{}.wav", clean_stem(stem_without(name, &["wav"])))
}

/// The name without the extension a project is opened or saved under, if it has one.
fn stem_of(name: &str) -> &str {
    stem_without(name, &PROJECT_KINDS)
}

fn stem_without<'a>(name: &'a str, kinds: &[&str]) -> &'a str {
    kinds
        .iter()
        .find_map(|kind| {
            let cut = name.len().checked_sub(kind.len() + 1)?;
            let extension = name.get(cut..)?;
            (extension.starts_with('.') && extension[1..].eq_ignore_ascii_case(kind))
                .then(|| &name[..cut])
        })
        .unwrap_or(name)
}

/// A stem made safe: each of `/ \ : * ? " < > |` and each control character becomes `_`; leading
/// and trailing dots and spaces are dropped; the stem is cut to a hundred characters and to two
/// hundred bytes, on a character's boundary, and trimmed again; a stem that is a Windows device
/// name gains a `_`, looked for last, so a cut and a trim cannot make one; and a stem left empty is
/// `Untitled`.
pub fn clean_stem(stem: &str) -> String {
    let replaced: String = stem
        .chars()
        .map(|character| {
            if character.is_control() || "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let trimmed = trim_dots_and_spaces(&replaced);
    let mut cut = String::new();
    for character in trimmed.chars().take(MOST_CHARACTERS) {
        if cut.len() + character.len_utf8() > MOST_BYTES {
            break;
        }
        cut.push(character);
    }
    let mut cleaned = trim_dots_and_spaces(&cut).to_owned();
    if DEVICE_NAMES
        .iter()
        .any(|device| cleaned.eq_ignore_ascii_case(device))
    {
        cleaned.push('_');
    }
    if cleaned.is_empty() {
        cleaned = "Untitled".to_owned();
    }
    cleaned
}

fn trim_dots_and_spaces(text: &str) -> &str {
    text.trim_matches(|character| character == '.' || character == ' ')
}

/// The table the name cleaning is held to, natively and in wasm: what is given and what is
/// offered.
#[cfg(test)]
pub const CLEANING_TABLE: [(&str, &str); 12] = [
    (". ", "Untitled.evil"),
    ("...", "Untitled.evil"),
    ("a?b", "a_b.evil"),
    ("x.rmp", "x.evil"),
    ("con.evil", "con_.evil"),
    ("theme?.rmp", "theme_.evil"),
    ("a/b\\c:d*e\"f<g>h|i", "a_b_c_d_e_f_g_h_i.evil"),
    ("tab\there", "tab_here.evil"),
    (" .song. ", "song.evil"),
    ("Song.RMP", "Song.evil"),
    ("lpt9", "lpt9_.evil"),
    ("COM10", "COM10.evil"),
];

/// The cases of the table that are made, not written out: a stem of 300 characters; one of 100
/// three-byte characters; one whose hundredth character is a dot; and `CON` followed by
/// ninety-seven spaces and an `x`. Each is given with what is offered.
#[cfg(test)]
pub fn made_cases() -> Vec<(String, String)> {
    let three_hundred = "a".repeat(300);
    let three_byte = "€".repeat(100);
    let dot_hundredth = format!("{}.{}", "b".repeat(99), "c".repeat(20));
    let device_after_the_cut = format!("CON{}x", " ".repeat(97));
    vec![
        (three_hundred, format!("{}.evil", "a".repeat(100))),
        (three_byte, format!("{}.evil", "€".repeat(66))),
        (dot_hundredth, format!("{}.evil", "b".repeat(99))),
        (device_after_the_cut, "CON_.evil".to_owned()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_in_the_table_is_offered_as_the_table_says() {
        for (given, offered) in CLEANING_TABLE {
            assert_eq!(project_file_name(given), offered, "{given:?}");
        }
        for (given, offered) in made_cases() {
            assert_eq!(project_file_name(&given), offered, "{given:?}");
        }
    }

    #[test]
    fn a_cleaned_stem_is_never_longer_than_its_limits() {
        for (given, _) in made_cases() {
            let stem = clean_stem(&given);
            assert!(stem.chars().count() <= MOST_CHARACTERS + 1, "{given:?}");
            assert!(stem.len() <= MOST_BYTES + 1, "{given:?}");
        }
    }
}
