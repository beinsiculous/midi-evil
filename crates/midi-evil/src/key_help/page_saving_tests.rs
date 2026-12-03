//! The browser build's page says what Save does as static text, there before the application has
//! loaded and so before it is known how the browser saves: both ways, each with where it applies,
//! written by the function that writes the help window's notes on saving.

use super::*;

const FIRST_LINE: &str = "<!-- From here to the line that ends it, the library's test \
     the_page_says_what_save_does_in_each_browser writes this text: change what Save does, and \
     paste what the test prints. -->";
const LAST_LINE: &str = "<!-- The end of what the library's saving test writes. -->";

fn page_saving() -> String {
    let mut html = vec![
        FIRST_LINE.to_owned(),
        format!("<h2>{SAVING_TITLE}</h2>"),
        "<ul>".to_owned(),
    ];
    html.extend(
        saving_notes(None)
            .into_iter()
            .map(|line| format!("<li>{line}</li>")),
    );
    html.push("</ul>".to_owned());
    html.push(LAST_LINE.to_owned());
    html.join("\n")
}

#[test]
fn the_page_says_what_save_does_in_each_browser() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../evil-web/index.html");
    let page = std::fs::read_to_string(path).unwrap();
    let wanted = page_saving();
    let held = page.find(FIRST_LINE).and_then(|start| {
        let end = page[start..].find(LAST_LINE)? + start + LAST_LINE.len();
        Some(&page[start..end])
    });
    assert!(
        held == Some(wanted.as_str()),
        "crates/evil-web/index.html must hold exactly this:\n{wanted}"
    );
}

#[test]
fn each_way_of_saving_says_its_own_and_the_two_tabs() {
    use crate::files_elsewhere::SavesBy;
    let writing = saving_notes(Some(SavesBy::Writing));
    let downloading = saving_notes(Some(SavesBy::Downloading));
    assert_eq!(writing[0], "Save writes the file you chose");
    assert_eq!(
        downloading[0],
        "Save downloads the file, and asks whether you kept it"
    );
    for lines in [&writing, &downloading, &saving_notes(None)] {
        assert!(lines.last().unwrap().contains("the last save wins"));
    }
}
