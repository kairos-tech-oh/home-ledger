# Releasing

How a version goes from `main` to every installed copy, and how Windows code
signing is switched on once there is a certificate.

## What a release is

Pushing a tag `vX.Y.Z` runs `.github/workflows/build.yml`:

1. `check` runs formatting, lints and every test.
2. `bundle` builds the Windows (NSIS, MSI) and Linux (deb, rpm, AppImage)
   installers. It runs only for a tag or a manual run from the Actions tab,
   and keeps its files for two days: the release is their permanent home.
   With the update key available it also writes a `.sig` beside each
   installer the updater can use.
3. `release` writes `latest.json` from those signatures and creates a **draft**
   GitHub release with everything attached.

A draft is invisible to installed copies. They read
`https://github.com/kairos-tech-oh/home-ledger/releases/latest/download/latest.json`,
which only resolves once the release is **published**. Publishing the draft
Actions made — not a new release made by hand from the tag — is what ships it.

## Branches

- **`develop`** is where work gathers. Every change arrives through a pull
  request into it, and those run the quick checks only (`check`: formatting,
  lints, every test). Dependabot opens its security updates against the default
  branch, `main`: change the base to `develop` before merging one.
- **`main`** is the default branch and holds only what has been released. The
  one way in is a **release pull request from `develop`**, which runs
  everything above and also builds the installers, unsigned, so a packaging
  problem shows before the tag. Slow checks that only a release needs, such as
  driving the app's screens, run here too.
- **A hotfix** branches from `main`, comes back to `main` in its own release
  pull request, and `main` is then merged into `develop`.
- **Every other branch**, hotfixes included, is named
  `feature/<some_feature_name>` and deleted once merged.

## Cutting one

1. In a pull request into `develop`, set the version in all four places,
   which must agree: `Cargo.toml` (`workspace.package.version`),
   `src-tauri/tauri.conf.json`, `package.json` and `ui/package.json` (and
   their lockfiles). In the same pull request, rename `## [Unreleased]` in
   `CHANGELOG.md` to `## [X.Y.Z] - YYYY-MM-DD` and start a new empty
   `Unreleased` above it. That section becomes the notes the app shows under
   "What's new".
2. Open the release pull request from `develop` into `main`, titled
   `Release X.Y.Z`, and wait for every check, the installer builds included.
3. Merge it, tag the merge commit on `main` `vX.Y.Z`, push the tag.
4. When the workflow is green, open the draft release, read it, replace the
   generated notes with the changelog section, and publish it.

Each copy checks on launch and offers the update; Settings → About checks on
demand. On Windows the installer runs passively and the app restarts itself.
On Linux each copy updates from its own package type: an AppImage replaces
itself, while a .deb or .rpm install runs `dpkg -i` or `rpm -U` through
`pkexec`. A deb or rpm build on a system without that tool (the .deb's binary
copied onto Arch, for instance) cannot update itself and says so; those
machines update by hand from the release page.

## The update key

Updates are signed with a minisign key. The public half is in
`src-tauri/tauri.conf.json` (`plugins.updater.pubkey`) and is compiled into
every build; the private half signs releases in CI. An installed copy refuses
any update the private key did not sign.

The private key and its password are held by the maintainer, outside the
repository, and are in the repository's Actions secrets as
`TAURI_SIGNING_PRIVATE_KEY` (the contents of the key file) and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

The workflow hands these, and the Azure signing secrets, only to the steps
that sign: the Tauri build steps, and `ci-config.mjs`, which is told only
whether the key is set. Package installs, the signing tool's install and every
third-party action run without them, and each action is pinned to a commit
rather than a movable tag. Keep it that way when editing `build.yml`: a step
that can read the update key can sign an update every installed copy accepts.

**If the private key is lost, installed copies can never be updated
automatically again**: a new key means a new public key, which only a manually
installed build carries. Keep it in a password manager as well as in the
secrets.

A build without the key — a local `npm run build`, a pull request from a fork
— simply produces no update artifacts. Only a tagged release insists on them.

## Windows code signing

Unsigned installers work, but Windows SmartScreen warns that the publisher is
unknown. Signing removes the "unknown publisher" and builds SmartScreen
reputation over time. The certificate names **Kairos Technologies** as the
publisher, validated as an organisation, so no person's name appears.

The workflow is wired for [Azure Trusted Signing](https://learn.microsoft.com/azure/trusted-signing/)
and switched off. To switch it on:

1. In Azure, create a Trusted Signing account, complete organisation identity
   validation for Kairos Technologies, and create a *public trust* certificate
   profile.
2. Create an app registration (service principal) with the *Trusted Signing
   Certificate Profile Signer* role on that account.
3. In the repository's Actions settings add:
   - variables: `AZURE_SIGNING_ENDPOINT` (the account's region endpoint, such as
     `https://eus.codesigning.azure.net`), `AZURE_SIGNING_ACCOUNT`,
     `AZURE_SIGNING_PROFILE`, and `WINDOWS_SIGNING` = `trusted-signing`;
   - secrets: `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`, `AZURE_TENANT_ID`.

`tools/release/ci-config.mjs` then adds a `signCommand` and the Windows job
installs `trusted-signing-cli` to run it. With `WINDOWS_SIGNING` set but a
setting missing, the build fails rather than shipping unsigned.

Linux packages are not Authenticode-signed; their integrity for updates comes
from the update key, as on Windows.

## The AppImage and libwayland

Left alone, Tauri's AppImage bundles the build machine's `libwayland-client`,
`-cursor`, `-egl` and `-server`, but not Mesa, which always comes from the
machine running the app. A Mesa newer than the bundled libwayland (Mesa 25 and
later: current Arch, Fedora, Ubuntu 26.04) cannot create an EGL display with
it, so WebKit's web process aborts with `Could not create surfaceless EGL
display: EGL_BAD_ALLOC` (or `EGL_BAD_PARAMETER`) and the window stays blank or
never opens. `WEBKIT_DISABLE_DMABUF_RENDERER` and similar variables do not help:
the abort happens before WebKit reads them. The `.deb` and `.rpm` link the
system's libwayland and are unaffected.

The fix is to not bundle libwayland, so the app uses the one matching the
system's Mesa. Its soname has not changed in over a decade, so this is safe.
Tauri has no setting for excluding a library, and the linuxdeploy it uses
predates the upstream excludelist entry for libwayland
([tauri-apps/tauri#15665](https://github.com/tauri-apps/tauri/issues/15665)).
So before bundling the AppImage, the workflow runs
`tools/release/appimage-gtk-plugin.sh`. That script puts linuxdeploy's GTK
plugin into Tauri's tool cache (`~/.cache/tauri`), pinned to a commit and
checked against a SHA-256, with one line appended that deletes
`libwayland-*.so*` from the AppDir. Tauri only downloads the plugin when the
cache lacks it, so the patched copy is the one used. The deletion runs before
the image is packed, and Tauri signs the AppImage afterwards, so the update
signature stays valid.

`tools/release/appimage-check.sh` then unpacks the AppImage and fails the job
if any `libwayland-*` is inside. Building the AppImage is still best effort,
but an AppImage that is built and would not start is not released, because
the updater gives every Linux copy that file.

To move the plugin to a newer commit, change `rev` and `sum` in the script
together. Once Tauri ships a bundler that leaves libwayland out, both steps can
go.
