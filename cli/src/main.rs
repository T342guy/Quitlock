use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::{Parser, Subcommand};
use quitlock::inspect::{self, KnownKey};
use quitlock::keyfile::KdfParams;
use quitlock::keystore::KeyStore;
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(
    name = "quitlock",
    version,
    about = "Set up a QuitLock phone and authorise changes to it over USB.",
    long_about = "Set up a QuitLock phone and authorise changes to it over USB.\n\n\
        Only key management and `inspect` exist so far; see docs/PROGRESS.md."
)]
struct Cli {
    /// Directory holding encrypted key files [env: QUITLOCK_KEY_DIR]
    #[arg(long, global = true, value_name = "DIR")]
    key_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Manage the signing keys kept on this computer
    #[command(subcommand)]
    Key(KeyCommand),
    /// Show what a bundle would change, in plain words
    Inspect {
        /// Bundle file
        bundle: PathBuf,
    },
}

#[derive(Subcommand)]
enum KeyCommand {
    /// Create a new key, encrypted with a passphrase
    New {
        /// Name for the key, for example "owner"
        name: String,
    },
    /// List keys with their public keys and key IDs
    List,
    /// Copy a key's encrypted file out, for backup or another computer
    Export {
        name: String,
        /// File to write; must not exist
        file: PathBuf,
    },
    /// Copy an encrypted key file in. It keeps its passphrase.
    Import {
        /// Name to store it under
        name: String,
        file: PathBuf,
    },
}

type AnyError = Box<dyn std::error::Error>;

/// Ask for the passphrase without echo. `QUITLOCK_PASSPHRASE` replaces the
/// prompt, for scripts and tests.
fn passphrase(confirm: bool) -> Result<Zeroizing<String>, AnyError> {
    if let Ok(value) = std::env::var("QUITLOCK_PASSPHRASE") {
        return Ok(Zeroizing::new(value));
    }
    let first = Zeroizing::new(rpassword::prompt_password("Passphrase: ")?);
    if confirm {
        let second = Zeroizing::new(rpassword::prompt_password("Passphrase again: ")?);
        if *first != *second {
            return Err("the two passphrases differ".into());
        }
    }
    Ok(first)
}

fn run(cli: Cli) -> Result<(), AnyError> {
    let store = KeyStore::at(match cli.key_dir {
        Some(dir) => dir,
        None => KeyStore::default_dir()?,
    });

    match cli.command {
        Command::Key(KeyCommand::New { name }) => {
            println!("Choose a passphrase for the new key '{name}'.");
            println!("There is no way to recover a forgotten passphrase. If the key is lost, the");
            println!("phone's keyless key replacement (after its delay) is the way back.");
            let entry = store.create(&name, passphrase(true)?.as_bytes(), KdfParams::DEFAULT)?;
            println!("Created key '{}' in {}", entry.name, store.dir().display());
            println!("  Public key: {}", hex::encode(entry.public_key));
            println!("  Key ID:     {}", hex::encode(entry.key_id));
            println!("Back it up with: quitlock key export {name} <file>");
        }
        Command::Key(KeyCommand::List) => {
            let entries = store.list()?;
            if entries.is_empty() {
                println!(
                    "No keys in {}. Create one with: quitlock key new <name>",
                    store.dir().display()
                );
            }
            for entry in entries {
                println!("{}", entry.name);
                println!("  Public key: {}", hex::encode(entry.public_key));
                println!("  Key ID:     {}", hex::encode(entry.key_id));
            }
        }
        Command::Key(KeyCommand::Export { name, file }) => {
            store.export(&name, &file)?;
            println!("Wrote the encrypted key '{name}' to {}", file.display());
            println!("It is still protected by its passphrase. To share a key with a partner,");
            println!("send only the public key shown by `quitlock key list`, never this file.");
        }
        Command::Key(KeyCommand::Import { name, file }) => {
            let entry = store.import(&name, &file)?;
            println!(
                "Imported key '{}' (key ID {})",
                entry.name,
                hex::encode(entry.key_id)
            );
        }
        Command::Inspect { bundle } => {
            let bytes = std::fs::read(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
            let known: Vec<KnownKey> = store
                .list()?
                .into_iter()
                .map(|e| KnownKey {
                    label: format!("your key '{}'", e.name),
                    public_key: e.public_key,
                })
                .collect();
            let now_ms = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64;
            print!("{}", inspect::describe(&bytes, &known, now_ms)?);
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
