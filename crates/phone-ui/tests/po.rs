// SPDX-License-Identifier: GPL-3.0-only
// The repo's po/ (one for Phone, Contacts and Messages) fits the @tr strings of every screen and of ui-shared.

#[test]
fn po_matches_the_screens() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ui = [
        "crates/phone-ui/ui",
        "crates/contacts-ui/ui",
        "crates/messages-ui/ui",
        "ui-shared",
    ]
    .map(|d| root.join(d));
    neoui_kit::po::check(&root.join("po"), &ui.each_ref().map(|p| p.as_path()));
}
