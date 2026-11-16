# Releases

How QuitLock releases are made, and how anyone can check one. The workflow is `.github/workflows/release.yml`.

## What a release contains

| File | What it is |
|---|---|
| `quitlock-<version>.apk` | The app, signed with the release key |
| `quitlock-<version>-linux-x86_64` | The CLI for Linux (static, musl) |
| `quitlock-<version>-windows-x86_64.exe` | The CLI for Windows |
| `SHA256SUMS` | SHA-256 of each file above, as `sha256sum` writes it |

While the repository is public, each file also has a build provenance attestation on GitHub: a signed statement that the release workflow built it from the tagged commit. (GitHub does not offer these for private repositories on ordinary plans, so the workflow skips the step there.)

The release CLI carries the SHA-256 of the release signing certificate. `quitlock provision` uses it to refuse an APK that claims to be QuitLock but is signed by anyone else. A CLI built without it (any local build) provisions dev builds only.

**Release certificate SHA-256:** not yet made. It will be written here once the key exists, and it never changes after that.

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
- A different JDK or Android build tools version may change the APK. The workflow uses Temurin 21 and the newest build tools on the runner; use the same if a comparison fails.

## Making the release key (once)

The release signing key never exists on a developer machine (`QUITLOCK_SPEC.md` section 13). It is made on a system that is not one, put into the repository's secrets, backed up offline, and the system is then shut down.

**Before the first release, fix the package ID.** `org.quitlock.app` is a placeholder (spec section 18). Android treats a different package ID as a different app, so it cannot change once phones run a release. To change it, update `namespace` and `applicationId` in `android/app/build.gradle.kts`, `RELEASE_PACKAGE` and `DEV_PACKAGE` in `cli/src/preflight.rs`, and the package checks in `release.yml`.

1. **Boot a clean system** that is not a developer machine: for example, a Linux live USB on a computer whose disks are not mounted. It needs a JDK (for `keytool`), `gh`, and network access only for the upload in step 3.
2. **Make the key:**
   ```
   keytool -genkeypair -keystore quitlock-release.p12 -storetype PKCS12 \
       -alias quitlock -keyalg RSA -keysize 4096 -validity 18250 -dname "CN=QuitLock"
   ```
   Choose a long random password. With PKCS12, the key password is the same as the keystore password. The key is valid for 50 years: Android refuses to update an app with a different key, so this one has to last.
3. **Put it into the repository**, in an environment named `release`:
   - In the repository settings, create the environment `release`. Under deployment branches and tags, allow only tags matching `v*`. Optionally, add required reviewers.
   - Add a ruleset protecting tags `v*`, so only maintainers can push them.
   - Upload the secrets and the certificate hash:
     ```
     gh auth login
     base64 -w0 quitlock-release.p12 | gh secret set QUITLOCK_KEYSTORE --env release
     gh secret set QUITLOCK_KEYSTORE_PASSWORD --env release     # prompts
     gh secret set QUITLOCK_KEY_PASSWORD --env release          # the same password
     echo quitlock | gh secret set QUITLOCK_KEY_ALIAS --env release
     keytool -exportcert -keystore quitlock-release.p12 -alias quitlock | sha256sum
     gh variable set QUITLOCK_RELEASE_CERT_SHA256 --body <the 64 hex digits above>
     ```
     The certificate hash is public. It is a repository variable, not a secret, so it shows in logs and can be published.
4. **Back it up offline**: the `.p12` file on two encrypted USB drives kept in different places, and the password on paper with each. If this key is lost, phones running QuitLock can never be updated again. They would need an exit (which waits out the delay) and a fresh install of a new key's build.
5. **Shut the system down.** Nothing of the key may stay on it or be copied to another computer.
6. Write the certificate hash at the top of this document and in the README, and commit that.

## Making a release

1. Check that `main` is green in CI.
2. Tag the commit and push the tag. The version is `MAJOR.MINOR.PATCH`, each from 0 to 999. The app's `versionCode` follows from it (1.2.3 becomes 1002003), and Android refuses to update to a lower one.
   ```
   git tag -s v0.1.0 -m "QuitLock 0.1.0"
   git push origin v0.1.0
   ```
3. The workflow then:
   - runs the tests;
   - builds the release APK and checks that it is the release package, at that version, not test-only;
   - signs it, and checks the signature against `QUITLOCK_RELEASE_CERT_SHA256`;
   - builds the CLI for Linux and Windows with the hash compiled in;
   - writes `SHA256SUMS`, attests every file, and creates a **draft** release.
4. Read the draft. Download the files and check them as in "Checking a release", at least steps 1, 3 and 4.
5. Publish it. Only then does `quitlock update --github` see it.

A tag that is not `vMAJOR.MINOR.PATCH`, or a repository without the variable or the secrets, fails in the first job, before anything is built or signed.
