//! `quitlock wifi`: setting this computer up to reach a phone over the local
//! network, and what is set up (docs/src/design/connecting.md, "Wi-Fi").

use std::net::SocketAddrV4;

use quitlock_core::config::Config;
use quitlock_core::files::now_ms;
use quitlock_core::inspect;
use quitlock_core::keystore::KeyStore;
use quitlock_core::link::{Link, Reach, Transport};
use quitlock_core::phone::{enrolled_keys, pull_config};
use quitlock_core::status::PhoneStatus;
use quitlock_core::wifi::links::{Linked, Links};
use quitlock_core::wifi::{self, dial, linkcert};

use crate::args::WifiCommand;
use crate::ui::{self, Paint, paint};
use crate::{AnyError, connect, parse_device_id, push_config, unlocked, with_link};

/// The way to the phone with `--address`, which means Wi-Fi.
pub(crate) fn transport(
    asked: Transport,
    address: Option<&str>,
) -> Result<(Transport, Option<SocketAddrV4>), AnyError> {
    let Some(address) = address else {
        return Ok((asked, None));
    };
    match asked {
        Transport::Auto | Transport::Wifi => {
            Ok((Transport::Wifi, Some(dial::parse_address(address)?)))
        }
        Transport::Usb | Transport::Adb => {
            Err("--address is for Wi-Fi: leave out --transport, or use --transport wifi".into())
        }
    }
}

pub(crate) fn run(reach: &Reach, store: &KeyStore, command: WifiCommand) -> Result<(), AnyError> {
    let links = Links::beside(store);
    match command {
        WifiCommand::Link { key } => {
            let signer = unlocked(store, key.as_deref())?;
            with_link(connect(reach)?, |link| {
                wifi::set_up(link, &links, &signer)?;
                ui::ok("This computer can now reach this phone over Wi-Fi.");
                turn_on(link, &signer)
            })
        }
        WifiCommand::Status => status(store, &links),
        WifiCommand::Forget { device_id } => forget(&links, device_id.as_deref()),
    }
}

/// Say how to use it, or how to turn it on first: with the phone's own
/// switch, or in the settings of an older phone, if the person wants and may.
fn turn_on(link: &mut Link, signer: &quitlock_core::keys::Signer) -> Result<(), AnyError> {
    let status = PhoneStatus::parse(&link.session.request("status")?);
    let config = pull_config(link)?;
    if status.wifi_on(Some(&config)) {
        how_to_use();
        return Ok(());
    }
    if status.wifi.is_some() {
        ui::warn("connecting over Wi-Fi is off on the phone, so it does not answer yet.");
        println!("  Turn it on from the phone: Settings, Extras, Connect over Wi-Fi. Then:");
        how_to_use();
        return Ok(());
    }
    let owner = enrolled_keys(link)?.0.contains(&signer.entry.public_key);
    ui::warn("connecting over Wi-Fi is off in the phone's settings, so it does not answer yet.");
    if owner && ui::interactive() && ui::yes_no("Turn it on now?", true)? {
        let config = Config {
            wifi: true,
            ..config
        };
        push_config(link, Some(signer), &config, None)?;
        how_to_use();
    } else {
        println!("  The owner can turn it on with `quitlock config edit`, under [connect], or in");
        println!("  Settings in the desktop app.");
    }
    Ok(())
}

fn how_to_use() {
    println!("  Unplug the phone, open QuitLock on it, and run any command. The phone and this");
    println!("  computer must be on the same network. If it is not found, give the address that");
    println!("  QuitLock shows, for example: quitlock --address 192.168.1.20 status");
}

fn status(store: &KeyStore, links: &Links) -> Result<(), AnyError> {
    let phones = links.all()?;
    if phones.is_empty() {
        ui::info(
            "This computer is not set up to reach a phone over Wi-Fi. Plug the phone in and run: quitlock wifi link",
        );
        return Ok(());
    }
    let keys = store.list()?;
    let now = now_ms()?;
    for phone in &phones {
        println!(
            "{}",
            paint(
                Paint::Bold,
                format!("Phone {}", hex::encode(phone.device_id))
            )
        );
        ui::field("State", state(phone, now));
        if let Some((cert, _, _)) = linkcert::decode(&phone.cert) {
            let name = keys
                .iter()
                .find(|k| k.key_id == cert.key_id)
                .map_or("a key that is not on this computer", |k| k.name.as_str());
            ui::field("Set up with", name);
            ui::field("Good until", inspect::format_time(cert.expires_ms));
        }
        if let Some(last) = phone.last {
            ui::field("Last at", last);
        }
    }
    Ok(())
}

/// What this computer knows without asking the phone.
fn state(phone: &Linked, now_ms: u64) -> &'static str {
    let over = linkcert::decode(&phone.cert).is_none_or(|(c, _, _)| c.expires_ms <= now_ms);
    if phone.refused {
        "refused by the phone; connect a cable and run `quitlock wifi link` again"
    } else if over {
        "run out; connect a cable and run `quitlock wifi link` again"
    } else {
        "set up"
    }
}

fn forget(links: &Links, device_id: Option<&str>) -> Result<(), AnyError> {
    let phones = links.all()?;
    let device_id = match (device_id, phones.as_slice()) {
        (Some(id), _) => parse_device_id(id)?,
        (None, [one]) => one.device_id,
        (None, []) => return Err("this computer is not set up for a phone over Wi-Fi".into()),
        (None, _) => {
            return Err(
                "this computer is set up for more than one phone; give the device ID from `quitlock wifi status`"
                    .into(),
            );
        }
    };
    if !links.forget(&device_id)? {
        return Err("this computer is not set up for that phone over Wi-Fi".into());
    }
    ui::ok("Forgotten. This computer no longer looks for that phone on Wi-Fi.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_means_wifi() {
        let at = Some("192.168.1.20");
        let (way, address) = transport(Transport::Auto, at).unwrap();
        assert_eq!(way, Transport::Wifi);
        assert_eq!(address.unwrap().to_string(), "192.168.1.20:45617");
        assert!(transport(Transport::Usb, at).is_err());
        assert!(transport(Transport::Auto, Some("8.8.8.8")).is_err());
        assert_eq!(
            transport(Transport::Adb, None).unwrap(),
            (Transport::Adb, None)
        );
    }
}
