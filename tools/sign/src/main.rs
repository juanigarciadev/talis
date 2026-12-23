//! Signs the files of a release, so that the programs can check that what they download was published by the
//! owner of the key and not just that it arrived whole.
//!
//!   talis-sign keygen          makes the key pair (once) and prints the public key to put in `shared/src/update.rs`
//!   talis-sign sign <version> <file>...  writes `<file>.minisig` next to each file
//!
//! The version goes inside the signature, and the programs only install a download whose signature names the version
//! it is offered as: give the one of the release (`0.4.2`).
//!
//! The secret key lives outside the repository, in `%USERPROFILE%\.talis\signing.key` (or where `TALIS_SIGNING_KEY`
//! says). Whoever has that file can publish updates that every installation will trust: keep a copy somewhere safe
//! and never commit it.
//!
//! shortcut: the secret key has no password, so that publishing needs no typing; give it one if the computer is shared.

use std::{env, fs, path::PathBuf, process::ExitCode};

fn key_path() -> PathBuf {
    env::var_os("TALIS_SIGNING_KEY").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env::var_os("USERPROFILE").or_else(|| env::var_os("HOME")).unwrap_or_default()).join(".talis").join("signing.key")
    })
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let path = key_path();
            if path.exists() {
                return Err(format!("{} already exists: it is not replaced, because everything signed with it would stop being trusted", path.display()));
            }
            let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).map_err(|e| e.to_string())?;
            let secret = pair.sk.to_box(Some("Talis release signing key")).map_err(|e| e.to_string())?.to_string();
            fs::create_dir_all(path.parent().unwrap_or(&path)).map_err(|e| e.to_string())?;
            fs::write(&path, secret).map_err(|e| e.to_string())?;
            let public = pair.pk.to_box().map_err(|e| e.to_string())?.to_string();
            println!("secret key: {}", path.display());
            println!("public key (second line): {}", public.lines().nth(1).unwrap_or_default());
            Ok(())
        }
        Some("sign") if args.len() > 1 => {
            let path = key_path();
            let text = fs::read_to_string(&path).map_err(|e| format!("cannot read the signing key {}: {e}", path.display()))?;
            let secret = minisign::SecretKeyBox::from_string(&text).and_then(|b| b.into_unencrypted_secret_key()).map_err(|e| e.to_string())?;
            let usage = || "usage: talis-sign sign <version> <file>...".to_owned();
            let version = args.get(1).ok_or_else(usage)?;
            // A file name here would sign the rest without their version.
            if version.split('.').count() != 3 || !version.split('.').all(|n| n.parse::<u64>().is_ok()) || args.len() < 3 {
                return Err(usage());
            }
            for file in &args[2..] {
                let data = fs::File::open(file).map_err(|e| format!("{file}: {e}"))?;
                let name = std::path::Path::new(file).file_name().and_then(|n| n.to_str()).unwrap_or(file);
                let signature = minisign::sign(None, &secret, data, Some(&format!("file:{name} version:{version}")), Some("Talis release")).map_err(|e| e.to_string())?;
                fs::write(format!("{file}.minisig"), signature.to_string()).map_err(|e| e.to_string())?;
                println!("signed {file}");
            }
            Ok(())
        }
        _ => Err("usage: talis-sign keygen | talis-sign sign <version> <file>...".into()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
