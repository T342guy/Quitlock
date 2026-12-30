---
title: "Releasing"
description: "How QuitLock releases are made and signed, what each release contains, and how anyone can check one."
---

How QuitLock releases are made, and how anyone can check one. The workflow is `.github/workflows/release.yml`.

## What a release contains

| File | What it is |
|---|---|
| `quitlock-<version>.apk` | The app, signed with the release key |
| `quitlock-<version>-linux-x86_64` | The CLI for Linux (static, musl) |
| `quitlock-<version>-windows-x86_64.exe` | The CLI for Windows |
| `quitlock-gui-<version>-linux-x86_64` | The desktop app for Linux |
| `quitlock-gui-<version>-windows-x86_64.exe` | The desktop app for Windows |
| `SHA256SUMS` | SHA-256 of each file above, as `sha256sum` writes it |

While the repository is public, each file also has a build provenance attestation on GitHub: a signed statement that the release workflow built it from the tagged commit. (GitHub does not offer these for private repositories on ordinary plans, so the workflow skips the step there.)

The release CLI and desktop app carry the SHA-256 of the release signing certificate. Provisioning uses it to refuse an APK that claims to be QuitLock but is signed by anyone else. A program built without it (any local build) provisions dev builds only.

**Release certificate SHA-256:** `30560cadc73805cf463e45e444bcafc8ba6895991c8789aa8b548ae36c63f7f5` (the key was made on 2026-12-17). It never changes. `keytool` writes it in capitals with colons: `30:56:0C:AD:C7:38:05:CF:46:3E:45:E4:44:BC:AF:C8:BA:68:95:99:1C:87:89:AA:8B:54:8A:E3:6C:63:F7:F5`.

## Checking a release

From the least effort to the most:

1. **The download is intact.** In the folder with the downloads and `SHA256SUMS`:
   ```
   sha256sum -c SHA256SUMS --ignore-missing
   ```
   This only catches damage on the way: whoever could replace a file could replace `SHA256SUMS` too.
2. **GitHub's workflow built it from the tagged commit**, with the [GitHub CLI](https://cli.github.com/):
   ```
   gh attestation verify quitlock-<version>.apk --repo <owner>/<repo>
   ```
3. **The APK is signed with the release key.** Compare the certificate hash above with:
   ```
   apksigner verify --print-certs quitlock-<version>.apk
   ```
   (`apksigner` comes with the Android SDK build tools.) `quitlock provision` does this check for you.
4. **The files match the source.** Check out the release's tag and rebuild:
   ```
   git checkout v<version>
   scripts/verify-release.sh quitlock-<version>.apk quitlock-<version>-linux-x86_64
   ```
   For the APK, it builds the unsigned release APK at the same version and compares every file inside the two. The signature sits outside those files (APK Signature Scheme v2 and v3; the old v1 scheme, which adds files, is turned off), so any difference is real. For the Linux CLI, it builds with the same Rust version, target and path remapping as the workflow, with the certificate hash from the APK compiled in, and compares the two binaries' SHA-256. The script's header lists what it needs.

How reproducible the builds are has been checked locally only, not yet against a CI build:

- Two builds of the CLI from copies of the source in different directories, with the workflow's path remapping, gave byte-identical binaries (x86_64 Linux, glibc target; no local paths left in the binary).
- A release APK built in a fresh copy of the source at a different path had exactly the same files inside as one built in the working tree and then signed.
- A different JDK or Android build tools version may change the APK. The workflow uses Temurin 27 and the newest build tools on the runner; releases up to 1.0.0-rc4 were built with Temurin 21. Use the same if a comparison fails.

## Making the release key (once)

The release signing key never exists on a developer machine ([Building](building.md#dev-and-release-builds)). It is made on a system that is not one, put into the repository's secrets, backed up offline, and the system is then shut down. The key in use was made otherwise, by the owner's choice ([Decisions](decisions.md#the-release-key-2026-12-17)); these steps stay the way to make any key after it.

**The package ID is fixed before the first release.** It is `org.quitlock` ([Decisions](decisions.md#package-id)). Android treats a different package ID as a different app, so it cannot change once phones run a release. It is under the project's domain `quitlock.org`, which must stay renewed.

0. **Start clean.** If a key was made before as a test, delete the `release` environment's secrets and the `QUITLOCK_RELEASE_CERT_SHA256` variable, and any tags and draft releases made with them (`git push origin :v0.1.0`, `gh release delete v0.1.0`). Nothing signed with a test key may ever be published: phones would then refuse every update signed with the real one.
1. **Boot a clean system** that is not a developer machine: for example, a Linux live USB on a computer whose disks are not mounted. It needs a JDK (for `keytool`), `gh`, and network access only for the upload in step 3.
2. **Make the key:**
   ```
   keytool -genkeypair -keystore quitlock-release.p12 -storetype PKCS12 \
       -alias quitlock -keyalg RSA -keysize 4096 -validity 18250 -dname "CN=QuitLock"
   ```
   Choose a long random password (`openssl rand -base64 30`, written on paper). With PKCS12, the key password is the same as the keystore password. The key is valid for 50 years: Android refuses to update an app with a different key, so this one has to last.

   The distinguished name is written into the certificate, which anyone can read from every release with `apksigner verify --print-certs`. Android does not check it, and it cannot change without a new key. `CN=QuitLock` is enough; leave out personal names, email addresses and places.

   The alias does not matter either: the workflow signs with the keystore's only key, whatever it is called. A keystore with more than one key is refused.
3. **Read the certificate hash** (it shows the alias too):
   ```
   keytool -list -v -keystore quitlock-release.p12
   ```
   It is the `SHA256:` line, in upper case with colons. The workflow wants it as 64 lower-case hex digits with no colons:
   ```
   keytool -list -v -keystore quitlock-release.p12 | sed -n 's/.*SHA256: //p' | tr -d : | tr A-F a-f
   ```
   The certificate hash is public. It is a repository variable, not a secret, so it shows in logs and can be published.
4. **Put it into the repository.** The secrets belong in an environment named `release`, not in the repository's own secrets: repository secrets can be read by a workflow run from any branch, environment secrets only by jobs that the environment allows, here version tags.
   - In the repository settings, create the environment `release` (Settings → Environments). Under deployment branches and tags, allow only tags matching `v*`. Optionally, add required reviewers.
   - Add a ruleset protecting tags `v*`, so only maintainers can push them.
   - A secret is text, and the keystore is a binary file, so it is stored in base64. Turn it into text first:
     ```
     base64 -w0 quitlock-release.p12 > keystore.txt
     ```
   - **In the browser:** in the `release` environment, add the environment secrets `QUITLOCK_KEYSTORE` (paste the whole of `keystore.txt`, one line), `QUITLOCK_KEYSTORE_PASSWORD` and `QUITLOCK_KEY_PASSWORD` (the same password). Under Settings → Secrets and variables → Actions → Variables, add the repository variable `QUITLOCK_RELEASE_CERT_SHA256` with the hash from step 3.
   - **Or with the [GitHub CLI](https://cli.github.com/)**, which needs `--repo` on a system without a clone of the repository:
     ```
     gh auth login
     R=<owner>/<repo>
     gh secret set QUITLOCK_KEYSTORE --env release --repo $R < keystore.txt
     gh secret set QUITLOCK_KEYSTORE_PASSWORD --env release --repo $R   # prompts
     gh secret set QUITLOCK_KEY_PASSWORD --env release --repo $R        # the same password
     gh variable set QUITLOCK_RELEASE_CERT_SHA256 --repo $R --body <the 64 hex digits>
     ```
   - Delete `keystore.txt`: it is the key, only encoded.
5. **Back it up offline**: the `.p12` file on two encrypted USB drives kept in different places, and the password on paper with each. If this key is lost, phones running QuitLock can never be updated again. They would need an exit (which waits out the delay) and a fresh install of a new key's build.
6. **Shut the system down.** Nothing of the key may stay on it or be copied to another computer. To read the backup again later (for its hash or alias), use a live system again, not a developer machine.
7. Write the certificate hash at the top of this page, and commit that.

## Registering with Google (once)

From 2027 Android refuses to install or update apps whose developer is not registered with Google ([Platform facts](platform-facts.md), item 27). The owner has signed up; the identity check is pending ([Decisions](decisions.md#registering-with-google-for-developer-verification-2026-12-24)). These steps come from Google's [console guide](https://developer.android.com/developer-verification/guides/android-developer-console) and [API reference](https://developer.android.com/developer-verification/guides/developer-console-api), and have not been done yet.

1. **Wait for the identity check.** Packages can be registered only after it.
2. **Add the package** on the Packages page of the Android Developer Console: the name `org.quitlock`, and the release certificate's SHA-256 from the top of this page.
3. **Prove the key is yours, if the console asks.** Google asks this for package names it already knows. The console gives a snippet, which goes into an APK signed with the release key:
   - Save the snippet as `adi-registration.properties` in a new folder `android/app/src/main/assets/`. Do not commit it.
   - Build a **release** build: `(cd android && ./gradlew :app:assembleRelease)`. A dev build has another package name, `org.quitlock.dev`.
   - Sign `android/app/build/outputs/apk/release/app-release-unsigned.apk` where the key may be read ([Making the release key](#making-the-release-key-once), step 6):
     ```
     apksigner sign --ks quitlock-release.p12 --out proof.apk app-release-unsigned.apk
     ```
   - Upload `proof.apk`, and only that. The key and its password are never uploaded.
   - Delete `proof.apk` and the `assets` folder afterwards. Never publish that APK.
4. **Wait for the status *Registered*,** which Google also sends by email. Then record it in [Open items](open-items.md) and here.

## Making a release

1. **Bring `main` up to date.** Work happens on `dev`; merge it into `main` and check that `main` is green in CI. Its run's summary shows the release notes so far and the next version the commits call for: a `fix` raises the patch number, a `feat` the minor one, and a breaking change the major one (the minor one while the version is 0.x).
2. **Set the version.** It is `MAJOR.MINOR.PATCH` (MAJOR from 0 to 20, the others from 0 to 999), or `MAJOR.MINOR.PATCH-rcN` for a release candidate (N from 1 to 98): a build of that release for testing, which comes before it. The app's `versionCode` follows from it, with two more digits for the stage, the candidate's number or 99 for the release itself: 1.2.3-rc4 becomes 100200304, and 1.2.3 becomes 100200399. Android refuses to update to a lower one, so a phone goes from a candidate to a later candidate or to the release, never back. The desktop programs show their own version (`quitlock --version`, the desktop app's side bar, the Windows file details), so `version` under `[workspace.package]` in `desktop/Cargo.toml` must match the tag; the workflow refuses a tag that does not. On `main`:
   ```
   # edit desktop/Cargo.toml: version = "1.0.0", and "=1.0.0" for quitlock-core below it
   (cd desktop && cargo update --workspace)   # Cargo.lock follows
   git commit -am "chore(release): 1.0.0"
   ```
3. **Tag that commit and push the tag:**
   ```
   git tag -s v1.0.0 -m "QuitLock 1.0.0"
   git push origin main v1.0.0
   ```
4. The workflow then:
   - checks that the tag matches `desktop/Cargo.toml`;
   - runs the tests;
   - checks the desktop programs' dependencies against the RustSec advisories, and makes no draft while one is open;
   - builds the release APK and checks that it is the release package, at that version, not test-only;
   - signs it in a job of its own, the only one that can read the signing secrets, which checks out no code and runs no build, and checks the signature against `QUITLOCK_RELEASE_CERT_SHA256`;
   - builds the CLI and the desktop app for Linux and Windows with the hash compiled in, and checks it is there;
   - writes the release notes from the commit subjects since the last tag ([Contributing](contributing.md#release-notes));
   - writes `SHA256SUMS`, attests every file, and creates a **draft** release.
5. **Read the draft,** and tidy its notes if a commit subject reads poorly. The first release has no earlier tag, so its generated notes list every commit since the project began: replace them with a short summary of what QuitLock is and does. A release that follows candidates lists only what changed since the last candidate: say what changed since the release before. Download the files and check them as in "Checking a release", at least steps 1, 3 and 4.
6. **Publish it as a full release, never a pre-release.** Setup in both programs fetches the release of its own version (tag `v` and the version), so a phone is set up with an app that speaks the same protocol as the program; with no such release it falls back to GitHub's latest. Updates (`quitlock update --github`, the desktop app's Update from GitHub) take the latest. GitHub's latest skips pre-releases, so a release marked as one would not be found. To say a release is experimental, say so in its notes. A release candidate is published the same way; its version already says what it is. Only once it is published do the programs see it.

A tag that is not `vMAJOR.MINOR.PATCH` or `vMAJOR.MINOR.PATCH-rcN`, one that does not match `desktop/Cargo.toml`, or a repository without the certificate variable fails in the first job, before anything is built. Missing signing secrets stop the signing job, before anything is published.

## The library on crates.io

`desktop/core` is published as [`quitlock-core`](https://crates.io/crates/quitlock-core), because QuitLock Circle is on crates.io, which takes no crate that depends on something kept elsewhere ([Decisions](decisions.md#the-library-on-cratesio-2026-12-30)). The programs are not: they come from the releases, signed.

Once a release is published, from its tag:

```sh
cd desktop
cargo publish -p quitlock-core --dry-run --locked
cargo publish -p quitlock-core --locked
```

- **A version stays for good.** It can be yanked, which stops new projects from choosing it, and never deleted or replaced. So publish only what has been released.
- **Its version is QuitLock's.** The programs ask for exactly that one, so a program and its library never come from different releases.
- **It holds no test vectors and no tests,** since those read `protocol/vectors`, outside the package.
