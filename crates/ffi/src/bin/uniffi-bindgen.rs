//! Kotlin bindings generator: `cargo run --bin uniffi-bindgen -- generate --library <lib> --language kotlin ...`
//! (called by the `generateUniffi` task in `android/app/build.gradle.kts`).
fn main() {
    uniffi::uniffi_bindgen_main()
}
