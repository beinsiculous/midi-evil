use super::*;
use std::path::{Path, PathBuf};

/// What WCAG 2.2 AA asks of words, and of the shapes a control or a note is known by.
const WORDS: f32 = 4.5;
const SHAPES: f32 = 3.0;

/// A row that holds a black key's pitch in the piano roll, darker than a panel.
const BLACK_KEY_ROW: Color32 = Color32::from_rgb(26, 23, 33);

#[track_caller]
fn reads(name: &str, color: Color32, surface: &str, fill: Color32, least: f32) {
    let found = contrast(color, fill);
    assert!(
        found >= least,
        "{name} on {surface} is {found:.2}, under {least}"
    );
}

fn surfaces() -> [(&'static str, Color32); 3] {
    [
        ("the background", BACKGROUND),
        ("a panel", PANEL),
        ("a raised surface", RAISED),
    ]
}

#[test]
fn contrast_is_what_wcag_says_it_is() {
    let most = contrast(Color32::BLACK, Color32::WHITE);
    assert!((most - 21.0).abs() < 0.01, "{most}");
    assert_eq!(contrast(TEXT, TEXT), 1.0);
    // The lightest grey that passes on white, a known figure.
    let grey = contrast(Color32::from_gray(118), Color32::WHITE);
    assert!((grey - 4.54).abs() < 0.01, "{grey}");
}

#[test]
fn every_colour_of_words_reads_on_every_surface_it_is_written_on() {
    for (surface, fill) in surfaces() {
        for (name, color) in [
            ("TEXT", TEXT),
            ("MUTED", MUTED),
            ("IVORY", IVORY),
            ("RED_TEXT", RED_TEXT),
            ("GREEN", GREEN),
            ("PURPLE", PURPLE),
        ] {
            reads(name, color, surface, fill, WORDS);
        }
        for index in 0..6 {
            let name = format!("track {}'s words", index + 1);
            reads(&name, text_color(track_color(index)), surface, fill, WORDS);
        }
    }
}

#[test]
fn words_read_on_hovered_pressed_and_selected_controls() {
    let context = egui::Context::default();
    install(&context);
    let visuals = &context.style_of(egui::Theme::Dark).visuals;
    for (surface, fill) in [
        ("a hovered control", visuals.widgets.hovered.bg_fill),
        ("a pressed control", visuals.widgets.active.bg_fill),
        ("a selected control", visuals.selection.bg_fill),
    ] {
        reads("TEXT", TEXT, surface, fill, WORDS);
        reads("IVORY", IVORY, surface, fill, WORDS);
    }
}

#[test]
fn what_is_known_by_its_shape_is_seen_on_every_surface() {
    for (surface, fill) in surfaces() {
        reads("CONTROL_OUTLINE", CONTROL_OUTLINE, surface, fill, SHAPES);
        reads("the focus ring", IVORY, surface, fill, SHAPES);
    }
    for (surface, fill) in [("a lane", BACKGROUND), ("a black key's row", BLACK_KEY_ROW)] {
        for index in 0..6 {
            let name = format!("track {}'s notes", index + 1);
            reads(&name, track_color(index), surface, fill, SHAPES);
        }
        reads("a selected note and its ring", IVORY, surface, fill, SHAPES);
    }
}

#[test]
fn words_read_on_notes_and_held_keys() {
    for index in 0..6 {
        let surface = format!("a note of track {}", index + 1);
        reads("INK", INK, &surface, track_color(index), WORDS);
    }
    reads("INK", INK, "a selected note", IVORY, WORDS);
    reads("words", words_on(RED), "a held key", RED, WORDS);
}

/// Every source file of this crate but its tests.
fn sources() -> Vec<(PathBuf, String)> {
    fn walk(directory: &Path, found: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_stem().unwrap().to_string_lossy().into_owned();
            if name.ends_with("tests") || name == "harness" {
                continue;
            }
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let source = std::fs::read_to_string(&path).unwrap();
                found.push((path, source));
            }
        }
    }
    let mut found = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(found.len() > 50, "only {} sources were found", found.len());
    found
}

/// The colours in `source` that are too dark for words and are given to words all the same: the
/// call each is in. A colour that reaches a call through a variable is not seen.
fn dark_words(source: &str) -> Vec<&str> {
    const WRITES_WORDS: [&str; 4] = ["colored_label(", ".color(", ".text_color(", ".text("];
    const TOO_DARK: [&str; 3] = ["theme::RED", "theme::BORDER", "theme::track_color("];
    let mut found = Vec::new();
    for call in WRITES_WORDS {
        for (start, _) in source.match_indices(call) {
            let mut depth = 0;
            let length = source[start..]
                .char_indices()
                .find_map(|(at, letter)| {
                    depth += i32::from(letter == '(') - i32::from(letter == ')');
                    (letter == ')' && depth == 0).then_some(at + 1)
                })
                .unwrap_or(source.len() - start);
            let written = &source[start..start + length];
            let light = written.replace("theme::RED_TEXT", "");
            if TOO_DARK.iter().any(|color| light.contains(color)) {
                found.push(written);
            }
        }
    }
    found
}

#[test]
fn no_source_writes_words_in_a_colour_too_dark_for_them() {
    assert_eq!(dark_words("ui.colored_label(theme::RED, why)").len(), 1);
    assert_eq!(
        dark_words("painter.text(at(1), x, theme::track_color(0))").len(),
        1
    );
    assert!(dark_words("ui.colored_label(theme::RED_TEXT, why); fill(theme::RED)").is_empty());
    for (path, source) in sources() {
        let found = dark_words(&source);
        assert!(found.is_empty(), "{}: {found:#?}", path.display());
    }
}

#[test]
fn text_is_of_the_four_sizes_and_none_is_under_eleven_points() {
    assert!(
        [CAPTION, BODY, TITLE, DISPLAY]
            .iter()
            .all(|size| *size >= 11.0)
    );
    let context = egui::Context::default();
    install(&context);
    for (style, font) in &context.style_of(egui::Theme::Dark).text_styles {
        let known = [CAPTION, BODY, TITLE, DISPLAY].contains(&font.size);
        assert!(known, "{style} is {}", font.size);
    }
    let mut found = Vec::new();
    for (path, source) in sources() {
        for (number, line) in source.lines().enumerate() {
            let sized = [
                ".size(",
                "FontId::proportional(",
                "FontId::monospace(",
                "FontId::new(",
            ];
            let by_hand = sized.iter().any(|call| {
                line.split(call)
                    .skip(1)
                    .any(|rest| rest.starts_with(|first: char| first.is_ascii_digit()))
            });
            if by_hand {
                found.push(format!(
                    "{}:{}: {}",
                    path.display(),
                    number + 1,
                    line.trim()
                ));
            }
        }
    }
    assert!(found.is_empty(), "sizes set by hand: {found:#?}");
}

#[test]
fn a_view_has_one_name_which_its_tab_has_in_capitals() {
    for (view, tab) in crate::workspace::View::ALL {
        assert_eq!(tab, view.name().to_uppercase());
    }
}

#[test]
fn one_of_anything_is_counted_as_one() {
    use crate::speech::counted;
    assert_eq!(counted(0, "part"), "0 parts");
    assert_eq!(counted(1, "part"), "1 part");
    assert_eq!(counted(2, "unique note"), "2 unique notes");
}

/// Hover texts that need no other home, each file's with where its words stand besides. Help that
/// stands nowhere else is given with `explained`, which a screen reader and a finger have too.
const HOVER_TEXTS: [(&str, usize, &str); 16] = [
    ("app.rs", 1, "the button's description"),
    (
        "app/bars.rs",
        4,
        "the button's name, and chords of the Keyboard notes",
    ),
    ("app/chrome.rs", 1, "the status line, cut short"),
    (
        "app/sound_library.rs",
        2,
        "the sound's file, named in its row",
    ),
    (
        "app/sounds.rs",
        3,
        "the button's name, and chords of the Keyboard notes",
    ),
    (
        "app/track_rack.rs",
        1,
        "the track's sound and notes, in the rack and in Song",
    ),
    (
        "app/transport_readout.rs",
        3,
        "the button's name, its chord and the readout's description",
    ),
    (
        "controls/parameter.rs",
        1,
        "how a pointer moves it; its field is beside it",
    ),
    (
        "controls/rocker.rs",
        2,
        "the switch's name, or its description while refused",
    ),
    (
        "keyboard.rs",
        5,
        "the piano's description, and the Center buttons' names",
    ),
    ("lane.rs", 1, "a chord of the Keyboard notes"),
    ("midi_input.rs", 1, "the button's name and description"),
    ("mixer.rs", 1, "the levels' description"),
    ("patch_lab/voice.rs", 1, "the envelope's caption"),
    ("piano_roll/note_bar.rs", 1, "a chord of the Keyboard notes"),
    ("piano_roll/toolbar.rs", 1, "a chord of the Keyboard notes"),
];

#[test]
fn no_help_is_only_for_a_pointer_that_hovers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found: Vec<(String, usize)> = sources()
        .into_iter()
        .map(|(path, source)| {
            let name = path.strip_prefix(&root).unwrap().to_string_lossy();
            (
                name.replace('\\', "/"),
                source.matches(".on_hover_text(").count(),
            )
        })
        .filter(|(name, count)| *count > 0 && name != "accessibility.rs")
        .collect();
    found.sort();
    let listed: Vec<_> = (HOVER_TEXTS.iter())
        .map(|(name, count, _)| ((*name).to_owned(), *count))
        .collect();
    assert_eq!(found, listed);
}
