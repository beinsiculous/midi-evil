//! What Load files… says, on either road: the desktop's sentences, which the browser's road says
//! too, and the browser's own, for sound files inspected in a worker and held by the page for the
//! visit.

use crate::instruments::SoundKind;

/// A pick that chose nothing, or whose every file was refused.
pub const NOTHING_LOADED: &str = "Nothing loaded";

/// `count` sounds loaded, the first assigned to the track.
pub fn loaded_and_assigned(count: usize) -> String {
    format!("Loaded {count} user instrument(s); Previous / Next cycles your library")
}

/// The same where the track's bank is unsaved, which nothing asked about.
pub fn loaded_beside_an_unsaved_draft(count: usize, kind: SoundKind) -> String {
    format!(
        "{}. The track keeps its unsaved {}",
        loaded_into_the_library(count),
        match kind {
            SoundKind::Synth => "patch",
            SoundKind::Kit => "bank",
        }
    )
}

/// `count` sounds loaded, and none assigned: the track's sound could not be, or may no longer be,
/// replaced.
pub fn loaded_into_the_library(count: usize) -> String {
    format!("Loaded {count} user instrument(s) into your library; the track's sound is unchanged")
}

/// One file that could not be loaded, by the name the platform gives it, and why: a part of the
/// load's sentence, after a semicolon.
pub fn could_not_load(name: &str, cause: &str) -> String {
    format!("could not load {name}: {cause}")
}

/// A load's sentence: what it came to, then each part about one file, in the order they were
/// picked, and a full stop.
pub fn load_outcome(outcome: &str, parts: &[String]) -> String {
    let mut sentence = outcome.to_owned();
    for part in parts {
        sentence.push_str("; ");
        sentence.push_str(part);
    }
    sentence.push('.');
    sentence
}

/// Said once the browser begins inspecting what was picked.
pub const LOADING: &str = "Loading sound files…";

/// Said of a file command refused while the picked files are inspected.
pub const STILL_LOADING: &str = "Loading sound files; cancel it or wait for it to finish.";

/// The transport's cancel, or Space, during the inspections, with nothing yet inspected.
pub const LOADING_CANCELLED: &str = "Loading cancelled.";

/// The transport's cancel, or Space, after `count` files were inspected, which stay loaded.
pub fn loading_cancelled_after(count: usize) -> String {
    format!(
        "Loading cancelled; loaded {count} user instrument(s) into your library; the track's \
         sound is unchanged."
    )
}

/// A pick of more files than the browser inspects at once, refused whole.
pub fn too_many_files(limit: usize) -> String {
    format!("More than {limit} files; load them in smaller groups.")
}

/// A picked file whose name lacks its kind's extension, refused unread: a patch's reference
/// without it names a built-in sound.
pub fn not_named_as(name: &str, extension: &str) -> String {
    format!("{name} is not a .{extension} file")
}

/// A picked file over the browser's limit, refused unread.
pub fn larger_than_the_browser_loads(name: &str, limit_bytes: u64) -> String {
    format!(
        "{name} is larger than the browser loads ({} MiB)",
        limit_bytes / 1_048_576
    )
}

/// A name picked twice in one pick: the first is inspected, the rest refused.
pub fn picked_more_than_once(name: &str) -> String {
    format!("{name} was picked more than once")
}

/// A loaded file that replaced an earlier one of its kind and name.
pub fn replaces_the_one_loaded_before(name: &str) -> String {
    format!("{name} replaces the one loaded before")
}

/// A loaded file that satisfies two or more different references of the open project.
pub fn serves(name: &str, references: &[&str]) -> String {
    match references {
        [first, second] => format!("{name} serves both {first} and {second}"),
        [rest @ .., last] => format!("{name} serves {} and {last}", rest.join(", ")),
        [] => format!("{name} serves nothing"),
    }
}

/// A loaded file whose read failed, or whose bytes are not what its inspection read, when a
/// render was given it.
pub fn loaded_file_unread(name: &str) -> String {
    format!("{name} could not be read, or has changed; load it again with Load files….")
}

/// Why an inspection failed when the file could not be read at the size it was picked at.
pub const INSPECTION_UNREAD: &str = "it could not be read, or has changed";

/// Why an inspection failed when its worker did not answer within its deadline.
pub const INSPECTION_TOO_LONG: &str = "its inspection took too long";

/// A user sound forgotten in the browser, its file let go.
pub fn forgot(name: &str) -> String {
    format!("Forgot {name}; load it again to use it.")
}

/// The remedy the browser adds to a render's sentence for a file it was not given.
pub const MISSING_FILE_REMEDY: &str = "; Load files… gives it.";

/// A render's failure as the browser says it: one for a file it was not given gains the remedy,
/// matched by the renderer's own words, which this crate does not own.
pub fn with_the_remedy(message: &str) -> String {
    let not_given = evil_render::SourceError::NotGiven {
        reference: String::new(),
    }
    .to_string();
    if message.ends_with(&not_given) {
        format!("{message}{MISSING_FILE_REMEDY}")
    } else {
        message.to_owned()
    }
}

/// A sound in the library whose file is not loaded, chosen where files are kept elsewhere.
pub fn not_loaded(reference: &str) -> String {
    format!(
        "{}{MISSING_FILE_REMEDY}",
        evil_render::SourceError::NotGiven {
            reference: reference.to_owned()
        }
    )
}

/// What a document adopted while files are loaded is told of them.
pub fn sounds_loaded_earlier(count: usize) -> String {
    format!("; {count} of its sounds are files loaded earlier this visit")
}

/// The Sound library's footer in the browser.
pub const BROWSER_LIBRARY_FOOTER: &str = "JSON synth patches · EVILKIT drum banks · Loaded files last for this visit; load them again \
     next time.";

/// Forget library entry's hover text in the browser, where forgetting lets the loaded file go.
pub const BROWSER_FORGET_HOVER: &str = "Forget this file for this visit; load it again to use it";

/// Load files…'s hover text in the browser.
pub const BROWSER_LOAD_HOVER: &str = "Load one or more instruments for this visit";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loads_sentence_joins_its_parts_in_order_and_ends_once() {
        assert_eq!(
            load_outcome(
                &loaded_and_assigned(2),
                &[
                    could_not_load("text.json", "expected value"),
                    replaces_the_one_loaded_before("lead.json"),
                ]
            ),
            "Loaded 2 user instrument(s); Previous / Next cycles your library; could not load \
             text.json: expected value; lead.json replaces the one loaded before."
        );
        assert_eq!(load_outcome(NOTHING_LOADED, &[]), "Nothing loaded.");
    }

    #[test]
    fn a_render_missing_a_file_gains_the_remedy_and_nothing_else_does() {
        assert_eq!(
            with_the_remedy(
                "could not resolve instrument source patches/lead.json: patches/lead.json is not \
                 among the files given"
            ),
            "could not resolve instrument source patches/lead.json: patches/lead.json is not \
             among the files given; Load files… gives it."
        );
        assert_eq!(
            with_the_remedy("the render worker stopped"),
            "the render worker stopped"
        );
    }

    #[test]
    fn a_file_serving_several_references_names_them() {
        assert_eq!(
            serves("lead.json", &["patches/lead.json", "lead.json"]),
            "lead.json serves both patches/lead.json and lead.json"
        );
        assert_eq!(
            serves("lead.json", &["a/lead.json", "b/lead.json", "lead.json"]),
            "lead.json serves a/lead.json, b/lead.json and lead.json"
        );
    }
}
