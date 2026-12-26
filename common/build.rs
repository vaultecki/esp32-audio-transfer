//! Reicht die Werte aus secrets.toml als Umgebungsvariablen an den Compiler weiter.

use std::{fs, path::Path};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (own, example) = (root.join("secrets.toml"), root.join("secrets.example.toml"));
    println!("cargo:rerun-if-changed={}", own.display());
    println!("cargo:rerun-if-changed={}", example.display());

    let file = if own.exists() {
        own
    } else {
        println!("cargo:warning=secrets.toml fehlt, benutze die Beispielwerte");
        example
    };
    let text = fs::read_to_string(&file).unwrap();
    let get = |key: &str| {
        text.lines()
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim() == key)
            .and_then(|(_, value)| parse_string(value.trim()))
            .unwrap_or_else(|| panic!("{key} fehlt oder ist ungültig in {}", file.display()))
    };

    let checks: [(&str, fn(usize) -> bool, &str); 5] = [
        ("wifi_ssid", |n| (1..=32).contains(&n), "1 bis 32"),
        (
            "wifi_password",
            |n| n == 0 || (8..=64).contains(&n),
            "0 oder 8 bis 64",
        ),
        ("audio_key", |n| n > 0, "mindestens 1"),
        ("espnow_pmk", |n| n == 16, "genau 16"),
        ("espnow_lmk", |n| n == 16, "genau 16"),
    ];
    for (key, valid, expected) in checks {
        let value = get(key);
        assert!(
            valid(value.len()),
            "{key}: Länge muss {expected} Bytes sein"
        );
        println!("cargo:rustc-env=SECRET_{}={value}", key.to_uppercase());
    }
}

/// Einfache TOML-Strings: "..." mit \" und \\ oder '...' ohne Escapes
fn parse_string(value: &str) -> Option<String> {
    let mut chars = value.chars();
    let quote = chars.next().filter(|c| matches!(c, '"' | '\''))?;
    let mut out = String::new();
    loop {
        match chars.next()? {
            c if c == quote => return Some(out),
            '\\' if quote == '"' => out.push(chars.next().filter(|c| matches!(c, '"' | '\\'))?),
            c => out.push(c),
        }
    }
}
