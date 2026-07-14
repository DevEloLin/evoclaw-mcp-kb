//! `evoclaw-mcp-kb doctor` — check every configured source is reachable and
//! print human-readable fixes for whatever is broken.

use std::path::PathBuf;

use eyre::Result;

use crate::config::{Config, SourceConfig};
use crate::sources::{assign_ids, build_one};

pub fn run(config_path: Option<PathBuf>, vault: Option<PathBuf>) -> Result<()> {
    let config = load(config_path, vault)?;

    println!("evoclaw-mcp-kb doctor");
    println!("  cache dir : {}", config.resolve_cache_dir().display());
    println!("  sources   : {}\n", config.sources.len());

    let mut all_ok = true;
    for (id, sc) in assign_ids(&config) {
        match build_one(id.clone(), sc) {
            Err(e) => {
                all_ok = false;
                println!("  [{id}] ✗ config problem: {e}");
                print_hint(sc);
            }
            Ok(src) => match src.list() {
                Ok(items) => println!("  [{id}] ✓ reachable — {} document(s)", items.len()),
                Err(e) => {
                    all_ok = false;
                    println!("  [{id}] ✗ cannot read: {e}");
                    print_hint(sc);
                }
            },
        }
    }

    println!();
    if all_ok {
        println!("All sources healthy. Run `evoclaw mcp test kb` to confirm EvoClaw can spawn it.");
    } else {
        println!("Some sources need attention — fix the items above and re-run `doctor`.");
    }
    Ok(())
}

fn print_hint(sc: &SourceConfig) {
    match sc {
        SourceConfig::Obsidian { vault, .. } => {
            println!(
                "        hint: check that the vault path exists and is a directory: {}",
                vault.display()
            );
        }
        SourceConfig::Feishu { app_secret_env, .. } => {
            println!("        hints (Feishu):");
            println!("          - export {app_secret_env}=<your app secret>");
            println!("          - the app must be PUBLISHED and admin-APPROVED");
            println!("          - add the app as a MEMBER of each wiki space");
            println!("          - grant scopes: wiki:wiki:readonly, docx:document:readonly, drive:drive:readonly");
            println!("          - double-check the App ID and space id(s)");
            println!("        see SETUP.md for the step-by-step walkthrough");
        }
    }
}

/// Load the config from explicit flags, or fall back to ~/.evoclaw/kb.toml.
fn load(config_path: Option<PathBuf>, vault: Option<PathBuf>) -> Result<Config> {
    if config_path.is_some() || vault.is_some() {
        return Config::load(config_path, vault);
    }
    let default = default_config_path();
    if default.as_ref().is_some_and(|p| p.exists()) {
        Config::load(default, None)
    } else {
        eyre::bail!(
            "no --config/--vault given and no config at ~/.evoclaw/kb.toml — run `evoclaw-mcp-kb setup` first"
        )
    }
}

fn default_config_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.home_dir().join(".evoclaw/kb.toml"))
}
