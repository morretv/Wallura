//! Die vier mitgelieferten Desk-Motive, direkt in die App eingebettet.
//!
//! 2.3.0 liest sie aus `assets/desktop`; der Rust-Installer kopiert diesen
//! Ordner nicht mit, deshalb liegen die JPEGs hier im Programm. Beim ersten
//! Gebrauch schreibt die App das gewählte Motiv in den Datenordner.

pub const THEMES: [(&str, &[u8]); 4] = [
    ("anime.jpg", include_bytes!("../../../assets/desktop/anime.jpg")),
    ("auto.jpg", include_bytes!("../../../assets/desktop/auto.jpg")),
    ("natur.jpg", include_bytes!("../../../assets/desktop/natur.jpg")),
    ("neon.jpg", include_bytes!("../../../assets/desktop/neon.jpg")),
];

pub fn theme(file: &str) -> Option<&'static [u8]> {
    THEMES
        .iter()
        .find(|(name, _)| *name == file)
        .map(|(_, bytes)| *bytes)
}
