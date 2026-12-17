//! `quitlock enrol`: enrol a key and settings on a new phone, or pair a new
//! key after Pair a new key (docs/src/design/authorisation.md).

use std::path::PathBuf;

use quitlock_core::bundle;
use quitlock_core::files::write_new;
use quitlock_core::keys::Signer;
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::Reach;
use quitlock_core::phone::{device_id_of, enrolled_keys, pull_config};

use crate::ui::{self, Paint, paint};
use crate::{
    AnyError, confirm_config, connect, parse_device_id, phone_secret, pick_key, push_config,
    report, show_config, unlock_with_secret, with_link,
};

/// `--rule DELAYED,AT_ONCE,TIGHTEN`.
pub(crate) fn parse_rule(text: &str) -> Result<quitlock_core::rule::Rule, AnyError> {
    let bad = "--rule takes three numbers, DELAYED,AT_ONCE,TIGHTEN: for example 1,2,0";
    let n: Vec<u64> = text
        .split(',')
        .map(|p| p.trim().parse::<u64>().map_err(|_| bad))
        .collect::<Result<_, _>>()?;
    let [delayed, at_once, tighten] = n[..] else {
        return Err(bad.into());
    };
    Ok(quitlock_core::rule::Rule {
        delayed,
        at_once,
        tighten,
    })
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn enrol(
    reach: &Reach,
    store: &KeyStore,
    key: Option<&str>,
    partners: &[String],
    rule: Option<&str>,
    to_file: Option<PathBuf>,
    device_id: Option<&str>,
    config: Option<quitlock_core::config::Config>,
) -> Result<(), AnyError> {
    let device_id = device_id.map(parse_device_id).transpose()?;
    let owner = pick_key(store, key)?;
    let mut partner_keys: Vec<[u8; 32]> = Vec::new();
    for hex_text in partners {
        let bytes: [u8; 32] = hex::decode(hex_text)
            .ok()
            .and_then(|b| b.try_into().ok())
            .ok_or("--partner must be a public key of 64 hex characters")?;
        if bytes == owner.public_key {
            return Err("a partner key must be a different key from the owner key".into());
        }
        if partner_keys.contains(&bytes) {
            return Err("the same partner key is given twice".into());
        }
        partner_keys.push(bytes);
    }
    if partner_keys.len() as u64 > quitlock_core::rule::MAX_PARTNERS {
        return Err("a phone has at most 10 partners".into());
    }
    let rule = rule.map(parse_rule).transpose()?;
    if let Some(rule) = rule
        && !rule.fits(partner_keys.len() as u64)
    {
        return Err(format!("--rule does not fit {} partner(s)", partner_keys.len()).into());
    }
    // Settings given on purpose may also go to a phone that is already
    // enrolled, as a config change; the recommended ones never replace those.
    let chosen = config.is_some();
    let config = config.unwrap_or_else(quitlock_core::config::Config::default_config);
    println!(
        "Enrolling with your key '{}'.",
        paint(Paint::Bold, &owner.name)
    );
    // The PIN or password is kept: it becomes the owner's phone PIN or password.
    let (signing_key, secret) = unlock_with_secret(store, &owner.name)?;
    // A key made before the phone's keypad rules may have one it cannot type.
    let phone_ok = quitlock_core::phone_secret::kind_of(&secret);
    if let Err(why) = &phone_ok {
        ui::warn(format!(
            "{why}. So it cannot be your phone PIN or password, and none is sent. Rebuild the key from its recovery phrase under a new one (`quitlock key restore`), then run `quitlock phone-secret send`."
        ));
    }

    let make = |device_id: [u8; bundle::DEVICE_ID_LEN],
                config: &quitlock_core::config::Config|
     -> Result<Vec<u8>, AnyError> {
        quitlock_core::phone::enrol_bundle(&signing_key, &partner_keys, rule, device_id, config)
    };
    let explain = |re_pair: bool, armed: bool| {
        if re_pair {
            ui::heading("Pair a new key");
            println!(
                "Your key '{}' replaces every key on the phone. The phone keeps its config.",
                paint(Paint::Bold, &owner.name)
            );
        } else {
            ui::heading("Enrol");
            println!(
                "This enrols your key '{}' as the owner key, with this config:",
                paint(Paint::Bold, &owner.name)
            );
            show_config(&config);
        }
        match partner_keys.len() {
            0 => println!("Solo mode: no partner key."),
            n => {
                println!("It also enrols {n} partner key(s).");
                for line in rule
                    .unwrap_or_default()
                    .describe(Some(n as u64), "out the delay")
                {
                    println!("  {line}");
                }
            }
        }
        if armed {
            println!("The phone stays armed; protection does not change.");
        } else {
            println!("Nothing is enforced until you arm QuitLock on the phone.");
        }
    };

    if let Some(path) = to_file {
        let device_id = match device_id {
            Some(id) => {
                explain(true, true);
                // Not connected, so the phone's config cannot be read here.
                if !chosen {
                    ui::warn(
                        "the bundle carries the recommended settings. On an armed phone, a re-pair must keep the settings in force or tighten them, so if the phone's are stricter it refuses this. Give your saved settings with --config to be sure.",
                    );
                }
                id
            }
            None => {
                explain(false, false);
                quitlock_core::phone::new_device_id()?
            }
        };
        write_new(&path, &make(device_id, &config)?)?;
        ui::ok(format!("Wrote the signed bundle to {}.", path.display()));
        println!(
            "  Copy it to the phone and use Import bundle from file in QuitLock. It expires in 24 hours."
        );
        println!(
            "  Then connect the phone and run `quitlock phone-secret send`, so your key's PIN or password works on the phone too."
        );
        return Ok(());
    }

    let (armed, re_pair) = with_link(connect(reach)?, |link| {
        let hello = link.session.hello.clone();
        if hello.state == "not_owner" {
            return Err("QuitLock is installed on the phone but is not the device owner yet. Finish setting it up with `quitlock provision` (or `quitlock setup`).".into());
        }
        if hello.mode != "none" && !hello.pairing {
            let (owners, _) = enrolled_keys(link)?;
            if !owners.contains(&owner.public_key) {
                return Err(format!("this phone already has keys enrolled, and your key '{}' is not one of them. To replace them (for example, a lost key), tap \"Pair a new key\" on the phone first.", owner.name).into());
            }
            if !chosen {
                return Err("your key is already enrolled on this phone. To change its settings, use `quitlock config push <file>` (or `quitlock enrol --config <file>`).".into());
            }
            ui::info(format!(
                "Your key '{}' is already enrolled on this phone, so the settings go as a config change.",
                owner.name
            ));
            let signer = Signer {
                entry: owner.clone(),
                key: signing_key.clone(),
            };
            push_config(link, Some(&signer), &config, None)?;
            // The phone may have taken the key but not the PIN or password.
            if phone_ok.is_ok() {
                phone_secret::deliver(
                    link,
                    &signer,
                    device_id_of(&hello)?,
                    bundle::Role::Owner,
                    &secret,
                )?;
            }
            return Ok((hello.state == "armed", false));
        }
        let re_pair = hello.pairing;
        let armed = hello.state == "armed";
        // A re-pair keeps the phone's config: while armed, a different one that
        // loosens would be refused, since the new keys must not skip the delay.
        let config = if re_pair {
            pull_config(link)?
        } else {
            config.clone()
        };
        let device_id = if hello.device_id.is_empty() {
            quitlock_core::phone::new_device_id()?
        } else {
            device_id_of(&hello)?
        };
        explain(re_pair, armed);
        report(&link.session.send_bundle(&make(device_id, &config)?, None)?)?;
        // Read the settings back: proof that the phone has what was chosen.
        confirm_config(link, &config)?;
        // An enrolment clears the phone secrets: the key's PIN or password
        // becomes the owner's at once, so the phone never lacks one.
        if phone_ok.is_ok() {
            let signer = Signer {
                entry: owner.clone(),
                key: signing_key.clone(),
            };
            phone_secret::deliver(link, &signer, device_id, bundle::Role::Owner, &secret)?;
        }
        Ok((armed, re_pair))
    })?;
    if !armed && !re_pair {
        ui::info("Next: on the phone, open QuitLock and tap Arm when you are ready.");
    }
    Ok(())
}
