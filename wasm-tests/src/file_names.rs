//! The name the browser offers a project under, held to its table in wasm: the application's own
//! file, compiled here by its path, since the application itself is not built for these tests.

use wasm_bindgen_test::wasm_bindgen_test;

// The application's test of the same table is compiled in with it; only these run here.
#[path = "../../crates/midi-evil/src/file_names.rs"]
#[allow(
    dead_code,
    reason = "the extensions and the native tests are the application's"
)]
mod names;

#[wasm_bindgen_test]
fn every_name_in_the_table_is_offered_in_wasm_as_on_the_desktop() {
    for (given, offered) in names::CLEANING_TABLE {
        assert_eq!(names::project_file_name(given), offered, "{given:?}");
    }
    for (given, offered) in names::made_cases() {
        assert_eq!(names::project_file_name(&given), offered, "{given:?}");
    }
}
