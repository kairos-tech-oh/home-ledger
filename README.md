# Home Ledger

A household balance sheet as a desktop application, for Windows and Linux.

Your data is yours and lives where you tell it to: a file on this computer, an
S3 bucket, Google Drive, a NAS share, or several of those with one of them in
charge and the rest as fallbacks.

> **Status: early, and not yet safe as your only record.** The foundation is
> built and tested — the domain model, every derived figure, the storage layer
> with its fallback logic, and the app shell — but some screens are missing and
> some paths have not been exercised against real data. Keep a backup, and turn
> on versioning if your store offers it. See [docs/STATUS.md](docs/STATUS.md)
> for exactly what works and what does not.

## What it looks like

Every figure here belongs to an invented household.

![The dashboard: net worth with its trend, cash flow, savings buckets, retirement and goals](docs/screenshots/dashboard-dark.png)

<table>
  <tr>
    <td width="50%"><a href="docs/screenshots/budget-flow-dark.png"><img src="docs/screenshots/budget-flow-dark.png" alt="The budget as a flow from each income stream through budget types to every line"></a><br><b>Budget flow.</b> Where each month's income goes.</td>
    <td width="50%"><a href="docs/screenshots/buckets-dark.png"><img src="docs/screenshots/buckets-dark.png" alt="Savings buckets with their targets, monthly funding and charges on open statements"></a><br><b>Buckets.</b> Savings set aside for each purpose, kept in real accounts.</td>
  </tr>
  <tr>
    <td><a href="docs/screenshots/spending-dark.png"><img src="docs/screenshots/spending-dark.png" alt="Spending for a month: totals, a daily calendar, and who spent the most"></a><br><b>Spending.</b> What the card statements itemise, by day, person and item.</td>
    <td><a href="docs/screenshots/planning-light.png"><img src="docs/screenshots/planning-light.png" alt="Every bucket projected a year ahead, with planned draws and progress to target"></a><br><b>Planning.</b> Every bucket carried forward, planned bills and all.</td>
  </tr>
  <tr>
    <td><a href="docs/screenshots/holdings-dark.png"><img src="docs/screenshots/holdings-dark.png" alt="Holdings grouped by account with value, cost and gain"></a><br><b>Holdings.</b> Positions by account, priced from the market.</td>
    <td><a href="docs/screenshots/retirement-dark.png"><img src="docs/screenshots/retirement-dark.png" alt="Retirement accounts with a projection to the target year at four growth rates"></a><br><b>Retirement.</b> Each plan, and where it could lead.</td>
  </tr>
</table>

Light and dark, in several styles. The dashboard in light:

<a href="docs/screenshots/dashboard-light.png"><img src="docs/screenshots/dashboard-light.png" alt="The dashboard in the light theme" width="50%"></a>

## Why it is built this way

**Rust holds every number.** Validation, caps, the audit trail, and every
derived figure live in Rust, not in the interface. The window is a renderer,
so a bug in the view cannot corrupt a balance, and anything headless — a CLI,
a scheduled report — gets identical arithmetic for free.

**Money is decimal, never a float.** `0.1 + 0.2` is not `0.3` in binary
floating point, and a savings bucket adjusted a few thousand times accumulates
the error. Amounts are fixed-point, rounded half away from zero because that is
what a person expects when they look at their own money.

**It is small.** A release build is a single native binary with a system
webview; there is no bundled browser and no bundled runtime.

## Where your data lives

One store is the **primary** and is the only one ever written. Any others are
**mirrors**, kept current and read only if the primary cannot be reached.

That is a deliberate choice. Two stores that can both accept writes will
eventually both hold edits the other does not, and merging two divergent copies
of one document is not a solvable problem in general. Keeping a single writer
means divergence cannot happen.

So when a store is unreachable, edits do not fail and they do not go somewhere
else. They queue in a durable **outbox** on this machine and land on the
primary when it returns, replayed onto whatever it holds by then.

| Store | Compare-and-swap | Notes |
|---|---|---|
| This computer | local lock | Safe for this machine. Nothing else can write it. |
| S3 | **native** | `If-Match`. Safe for several machines at once. |
| Google Drive | **native** | Revision `If-Match`. Safe for several machines. |
| NAS / network share | best effort | SMB and NFS do not lock dependably. Fine as a mirror; refused as a primary unless you say so explicitly. |

The change history travels the same way: each install publishes its own
history object to the primary, and every machine's History tab shows them all,
labelled with the machine that made each edit. See
[docs/STORAGE.md](docs/STORAGE.md).

A store that cannot promise a real compare-and-swap is not allowed to be the
primary by default, because a fallback chain that treats a network share and an
S3 bucket as equivalent will quietly lose writes on the share.

Nothing leaves the machine for an outside service unless you connect one: share
prices from Finnhub, bank connections through Plaid
([docs/BANK-CONNECTIONS.md](docs/BANK-CONNECTIONS.md)), or an AI review from
Anthropic, OpenAI, Google or a local model, which sends a copy of your figures
with names replaced ([docs/AI-REVIEW.md](docs/AI-REVIEW.md)).

## From the command line

`hl` reads and changes the same ledger from a terminal or a script, through the
same rules and into the same history, signed `cli`:

```sh
hl summary
hl payday Alex
hl statement import "Chase Sapphire" Chase.csv --bucket Groceries
hl --json buckets | jq '.[] | select(.committedShort != null)'
```

See [docs/CLI.md](docs/CLI.md) for every command.

## Building it

Requires [Rust](https://rustup.rs) and Node 22+.

```sh
npm install && npm --prefix ui install
npm run dev      # run it, with the UI hot-reloading
npm run build    # produce installers for this platform
npm run check    # types, formatting, lints and tests
```

On Linux you also need the webview development packages:

```sh
# Debian/Ubuntu
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev patchelf
# Arch
sudo pacman -S webkit2gtk-4.1 gtk3 librsvg
```

On a Mac, `tools/macos-install.sh` checks the toolchain and builds the app.
macOS is not a release target and a build there is unsigned, but it works for
development: see [docs/MACOS.md](docs/MACOS.md).

Windows installers are built in CI on a Windows runner rather than
cross-compiled, because NSIS, the WebView2 bootstrapper and code signing all
misbehave under cross-compilation. Pushing a `v*` tag drafts a release with the
installers attached.

## Layout

```
crates/ledger-domain   the shapes a ledger is made of, and how input is cleaned
crates/ledger-math     every derived number; pure functions, no I/O
crates/ledger-writer   the only thing that changes a ledger; validation + audit
crates/ledger-store    where it lives: the Store trait, outbox, fallback engine
crates/ledger-config   configured stores, secrets, and building an engine from them
src-tauri              the desktop shell and the commands the UI may call
ui                     Svelte 5 + TypeScript; renders what Rust computes
```

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) covers setting
up, the rules the code keeps, and how a change is proven. Changes by release
are in [CHANGELOG.md](CHANGELOG.md).

Please report security problems privately, as [SECURITY.md](SECURITY.md)
describes, rather than in a public issue.

## License

Home Ledger is licensed under the [Apache License 2.0](LICENSE).
