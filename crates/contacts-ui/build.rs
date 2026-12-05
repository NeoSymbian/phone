// SPDX-License-Identifier: GPL-3.0-only
//! Compiles the screens with the neoui kit (`@neoui`) and the parts Phone, Contacts and Messages share
//! (`@phone-shared`, the repo's `ui-shared/`), with the kit's translations and the repo's own (`po/`).

fn main() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    neoui_kit::compile_po(
        "ui/app.slint",
        &[("phone-shared", root.join("ui-shared"))],
        &[root.join("po")],
    );
}
