//! The gate's zip fixture made by the render worker's own work in wasm, into the concatenating
//! sink: each entry's name, size and CRC-32 as the tracked file's wasm column holds them, which the
//! gate's rows hold the browser's zips to. The desktop's column is held by the worker crate's
//! native test of the same fixture against the desktop's renders.

use evil_render::SourceKind;
use evil_render_worker::wire::{Answer, DosTime, GivenFile, ZipBatch};
use evil_render_worker::work::{Concatenating, ZipBreakage, ZipOrder, make_zip};
use wasm_bindgen_test::wasm_bindgen_test;

const FOUR_TRACKS: &str =
    include_str!("../../coordination/web/probes/fixtures/zip-four-tracks.evil");
const FOUR_TRACKS_ENTRIES: &str = include_str!("../fixtures/expected/zip-four-tracks-entries.txt");
const LEAD: &[u8] = include_bytes!("../fixtures/lead.json");

fn u16_at(bytes: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

/// Each entry of a stored zip as its directory records it: the name, the size and the CRC-32.
fn directory(archive: &[u8]) -> Vec<(String, u32, u32)> {
    let end = archive.len() - 22;
    let mut at = u32_at(archive, end + 16) as usize;
    (0..u16_at(archive, end + 10))
        .map(|_| {
            let name_length = u16_at(archive, at + 28);
            let name = String::from_utf8(archive[at + 46..at + 46 + name_length].to_vec()).unwrap();
            let entry = (name, u32_at(archive, at + 24), u32_at(archive, at + 16));
            at += 46 + name_length;
            entry
        })
        .collect()
}

#[wasm_bindgen_test]
fn the_gates_zip_fixture_makes_the_tracked_entries_in_wasm() {
    let mut lines = Vec::new();
    for (batch, label) in [(ZipBatch::Stems, "stems"), (ZipBatch::Parts, "parts")] {
        let mut sink = Concatenating::default();
        let answer = make_zip(
            ZipOrder {
                project_text: FOUR_TRACKS.to_owned(),
                files: vec![GivenFile {
                    kind: SourceKind::Patch,
                    reference: "patches/missing.json".to_owned(),
                    bytes: LEAD.to_vec(),
                }],
                batch,
                modified: DosTime::of(2026, 12, 5, 13, 45, 30),
                limit_bytes: 3 * 1_024 * 1_024 * 1_024,
                limit_entries: 5_000,
            },
            &mut sink,
            ZipBreakage::default(),
        );
        assert!(matches!(answer, Answer::MadeInStore { .. }));
        for (name, size, crc) in directory(&sink.0) {
            lines.push(format!("{label} {name} {size} {crc:08x}"));
        }
    }
    let tracked: Vec<String> = FOUR_TRACKS_ENTRIES
        .lines()
        .map(|line| {
            let columns: Vec<&str> = line.split(' ').collect();
            [columns[0], columns[1], columns[2], columns[4]].join(" ")
        })
        .collect();
    assert_eq!(
        tracked,
        lines,
        "the tracked wasm entries are not what wasm makes:\n{}",
        lines.join("\n")
    );
}
