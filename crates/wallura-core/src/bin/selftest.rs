//! Start-Selbsttest: prüft mit dem Produktions-Client zwei echte HTTPS-Ziele.
//!
//! Aufruf: `cargo run -p wallura-core --bin wallura-selftest`
//! Rückgabewert 0 = alles in Ordnung, 1 = Netz oder TLS kaputt.
//!
//! Der Release-Workflow ruft genau dieses Programm auf; scheitert es, gibt es
//! kein Release (siehe `.github/workflows/release-rust.yml`).

fn main() {
    println!("Wallura {} – HTTPS-Selbsttest", wallura_core::APP_VERSION);
    match wallura_core::http::selftest() {
        Ok(lines) => {
            for line in lines {
                println!("OK    {line}");
            }
            println!("ALLES GRÜN");
        }
        Err(error) => {
            eprintln!("FEHLER {error}");
            std::process::exit(1);
        }
    }
}
