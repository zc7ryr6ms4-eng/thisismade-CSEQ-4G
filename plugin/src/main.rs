//! Standalone-Fassung (nur zum Testen und für Bildschirmfotos).
use nih_plug::prelude::*;
use thisismade_cseq_4g::Cseq;

fn main() {
    nih_export_standalone::<Cseq>();
}
