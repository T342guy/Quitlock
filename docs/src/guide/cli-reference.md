---
title: "CLI reference"
description: "Every quitlock command, from setting a phone up to keys, partners and changes, with the options most commands take."
---

`quitlock --help` and `quitlock <command> --help` give the full options of each command; this page is the overview.

## Setting up

| Command | What it does |
|---|---|
| `quitlock setup` | Set up a phone step by step: your key, the phone, the app and a first config |
| `quitlock setup --udev` | Linux: show, and offer to install, the udev rule the USB accessory needs |
| `quitlock provision --check` | What stops this phone being set up; changes nothing |
| `quitlock provision <apk>` or `--github [--tag <tag>]` | Clear what blocks setup (asking first), install the app (with `--github` and no tag, the release of this CLI's version, or the latest if there is none), make it device owner, enrol your key; `--config <file>` enrols those settings instead of the defaults; `--partner <hex>` (up to ten times) enrols partners with it, and `--rule DELAYED,AT_ONCE,TIGHTEN` their rule |
| `quitlock enrol [--config <file>]` | Enrol your key and settings on a new phone, or pair a new key after Pair a new key on the phone. On a phone your key is already enrolled on, `--config` sends the settings as a config change |

## Keys

| Command | What it does |
|---|---|
| `quitlock key new <name>` | Create a key, locked by a PIN or password; shows its recovery phrase once |
| `quitlock key restore <name>` | Rebuild a key from its 24-word recovery phrase |
| `quitlock key phrase <name>` | Show a key's recovery phrase again |
| `quitlock key list` | Keys with public keys and fingerprints |
| `quitlock key export <name> <file>` | Copy the encrypted key file out, for backup |
| `quitlock key import <name> <file>` | Copy an encrypted key file in |
| `quitlock key add --owner <name or hex>` | Enrol another owner key on the phone |
| `quitlock key remove --owner <name or hex>` | Remove an owner key from the phone |

## Looking at the phone

| Command | What it does |
|---|---|
| `quitlock status` | State, mode, countdown, self-check result and, while armed, the suspended apps |
| `quitlock dash` | A live view: overview, history, config. `q` quits |
| `quitlock log pull [--out <file>]` | The phone's history of changes, with its hash chain checked |
| `quitlock log verify <file>` | Check a saved history (from `log pull --out`, or saved on the phone) |
| `quitlock config edit` | Open the phone's config in your editor; send what you changed |
| `quitlock config pull [file]` | Fetch the config the phone is using (replaces an existing file after asking) |

## Changing things

| Command | What it does |
|---|---|
| `quitlock config init [file]` | Write a config file with the defaults, to edit |
| `quitlock config validate [file]` | Check a config file, show what it says, and check its DNS filter hosts answer |
| `quitlock config push <file>` | Show what would change, sign it, send it |
| `quitlock update <apk>` or `--github [--tag <tag>]` | Sign and send a new version of the app. Refuses one the phone would refuse (an older version, another build, a dev phone) and the version the phone already has, unless `--reinstall` |
| `quitlock exit request` | Remove QuitLock, after the delay |
| `quitlock send <bundle>` | Send an already signed bundle |
| `quitlock inspect <bundle>` | Show what a bundle would change, in plain words |

## Partners and phone secrets

| Command | What it does |
|---|---|
| `quitlock partner invite` | Owner: write an invite file for a partner far away |
| `quitlock partner join [<invite>]` | Partner: make your key and join, in person or from an invite |
| `quitlock partner accept <reply>` | Owner: enrol a remote partner from their reply |
| `quitlock partner review` | Partner, with the phone: approve the change waiting on it |
| `quitlock partner sign <bundle>` | Partner, far away: check a change and approve it |
| `quitlock partner list` | Show the phone's partners and its rule, in words |
| `quitlock partner rule [--delayed N] [--at-once N] [--tighten N]` | Owner: change how many partners changes need ([Several partners](partner.md#several-partners)) |
| `quitlock partner remove [--partner <hex or name>]` | Owner: remove a partner (needs your partners as the rule says); name which when there are several |
| `quitlock phone-secret send [--partner] [--key <name>]` | Make your key's PIN or password your phone PIN or password (the partner's with `--partner`). Enrolling sends the owner's by itself |

## Wi-Fi

A computer on the same network can reach the phone without a cable, while QuitLock is open on it ([Without a cable](desktop-app.md#without-a-cable)).

| Command | What it does |
|---|---|
| `quitlock wifi link [--key <name>]` | Over a cable: set this computer up for the phone, with your owner or partner key. If Wi-Fi is off on the phone, it says where to turn it on; for a phone on 1.0.0-rc5, it offers the owner to change the setting |
| `quitlock wifi status` | Which phones this computer is set up for, with which key, until when, and where each was last reached |
| `quitlock wifi forget [<device ID>]` | Forget a phone on this computer; name which when there are several |

Once set up, every command that reaches the phone tries Wi-Fi by itself when no cable does.

## Options most commands take

| Option | Meaning |
|---|---|
| `--key <name>` | Which of your keys to use; the default is your only key, and a terminal offers a menu when there are several |
| `--transport auto\|usb\|adb\|wifi` | How to reach the phone; `auto` uses adb when the phone has it on, otherwise the USB accessory (Linux), and Wi-Fi when neither reaches a phone and this computer is set up for one |
| `--address <IP[:PORT]>` | Over Wi-Fi: the phone's address, as QuitLock shows it on the phone, when it is not found by itself. Local addresses only |
| `--adb <path>` | The adb program, if not on your path |
| `--to-file <path>`, `--out <path>` | Write the signed bundle to a file instead of sending it. It still connects to read the phone's ID and state; when a partner must approve, it sends the bundle and also writes it, for them |
| `--device-id <hex>` | With `--to-file`, for `enrol`, `exit request`, `config push` and `update`: write the file without connecting, for the phone with this ID (shown under **Leave or recover**). With `enrol`, it pairs a new key on a phone that already has one |
| `--draft` | Send it unsigned, to be approved on the phone with your phone PIN or password |
| `-y`, `--yes` | Do not ask "Send it?" before a loosening change |
| `--key-dir <dir>` | Where key files are kept |

## Environment

| Variable | Meaning |
|---|---|
| `QUITLOCK_KEY_DIR` | Where key files are kept |
| `QUITLOCK_PASSPHRASE` | The key's PIN or password, for scripts and tests |
| `QUITLOCK_PHRASE` | The recovery phrase for `key restore`, for scripts and tests |
| `NO_COLOR` | Set to turn colour off |
| `GH_TOKEN`, `GITHUB_TOKEN` | For `--github` against a private repository |
