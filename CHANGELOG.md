# Changelog

What changed in each release, newest first. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/). Before 1.0, a minor version may
change anything.

The public history begins after 0.1.1, so the two releases before it are
described here but have no tags of their own.

## [Unreleased]

## [0.6.5] - 2026-12-30

### Added
- A budget line that feeds a bucket shows that bucket's total beside it, in the
  Budget page's Cards and Table views and on hover in its Flow view.

### Changed
- Wishes of the same priority are listed by price, highest first, instead of by
  which has waited longest. The order is also the one in which wishes on the
  same bucket are counted as coming first. `hl wishes` follows it too.

### Fixed
- Sections folded on the Accounts and Budget pages stay folded after going to
  another page and back, as they already did on Buckets and Holdings. Planning
  and the Wishlist's "Off the list" likewise stay as they were left.

## [0.6.4] - 2026-12-28

### Fixed
- In the Budget page's Flow view, clicking anywhere on a type's band or label
  rolls its lines up or opens them again. Only the narrow block and the letters
  of its name used to take the click.

## [0.6.3] - 2026-12-28

### Added
- **A wishlist** under Plans → Wishlist, for things you want but have not
  committed to. Give a wish a price, a priority, a link and the bucket you
  would buy it from, and it says when that bucket could cover it, counting
  what goes in each month and leaving enough for the draws already planned.
  Wishes on the same bucket are ranked by priority, then by which has waited
  longest, and each shows how far the ones ahead push it back. Each also shows
  how long it has been on the list. When you decide, mark it bought (taking it
  out of a bucket or not), make it a goal, plan the day you buy it, or drop
  it; what left the list is kept below it and can be put back. Wishes count
  towards no goal, total or AI review. `hl wishes` shows the list.

### Fixed
- The planned draws window on the Budget page no longer runs past its own right
  edge, its fields are spaced like every other form, and a long schedule wraps
  instead of being cut off.

## [0.6.2] - 2026-12-27

### Added
- **A getting started checklist** on the Dashboard of a new ledger: income,
  accounts, a budget, buckets, and optionally a first transaction. Each is
  ticked off as the ledger gains it, and a pop-up then offers to open the page
  for the next one. Turn it off, or back on, under Settings → General.
- **A cash-flow calendar** under Cash flow → Calendar. Paydays and the bills
  planned on budget lines are laid out day by day for the next 30, 60 or 90
  days, with each checking and savings account's balance as they land, its
  lowest point, and a warning on the first day it would end below an amount
  you choose. Each day shows what comes in, what goes out and the
  difference; click it for everything on it and each balance that evening.
  Give each income stream a payday on the Income page to put it on the
  calendar; anything that cannot be placed is listed with what it is missing.
- **Goals with a date.** Give a goal a "wanted by" date as well as a target,
  and its card says what the bucket needs each month to get there, against
  what the budget puts in, and whether that is on track or how far short it
  will fall. Draws planned out of the bucket before the date are counted, the
  same way Planning counts them. `hl goals` shows the date and the pace too.
- **Undo from History.** Open a change on the History page and choose "Undo
  this change…" to take it back: a record made is deleted again, an edit's
  fields are put back, a deleted record returns under its own id, and money
  put into, taken out of or moved between buckets goes back. An undo is a
  change like any other, synced and listed, and can itself be undone. A
  change whose record has been edited again since is not undone, so the
  later edit is never lost. Once undone, a change is closed: undoing the
  undo puts it back, and from then on that newest step is the one to undo.
  Works for changes made from this version on.
- **Pay, raises, bonuses and the employer's share in retirement plans.** Plan
  on a retirement account now takes a salary, the raise expected each year, a
  yearly bonus, an employer match (a share of what you put in, up to a share
  of pay) and an employer base share of pay that is added whatever you put
  in, counting pay up to a cap, or a fixed sum a year. The projection grows
  pay and your contribution with each raise, adds the bonus once a year, and
  splits what was paid in between you and the employer. Automatic top-ups add
  the employer's share too.
- **Top-ups buy your funds.** A target weight on a retirement account can name
  one of the account's holdings, and that share of each automatic top-up buys
  it at its price, recorded as a trade; the rest stays cash on the account.
  "+ This account's holdings" adds a weight for each fund the account holds.
- **Choose how costs are split between earners.** The household's costs are
  still split by income unless you choose otherwise: Change split on the
  Income page sets each earner's share, which must add up to 100%. Budget
  lines and each earner's payday into the buckets follow it. A split that no
  longer names everyone who earns, after a new earner's income is added, is
  set aside and costs follow income until it is chosen again.

### Changed
- **A bucket that still holds money can be deleted.** The delete asks which
  bucket the money moves to, unlocking it first if need be, so no account
  changes by itself. Each step is in the history and can be undone.
- **The retirement plan form is easier to read.** Pay, the employer match and
  the employer's own contribution each have a heading, every label sits above
  its box, and the employer's first-year share is shown as you type.
- **Buckets are grouped by the account they are kept in**, the way Accounts
  and Budget group theirs, with each account's buckets added up on its
  heading. Click a heading to fold its buckets away, or use Collapse all;
  folded accounts stay folded on this computer.
- **The daily spending calendar** on the Spending page names a day's total
  and number of charges right beside the square you point at, and a click
  lists that day's charges.
- **The retirement projection follows a saved plan at once.** It used to keep
  the figures it opened with until the page was left and opened again.
- **Reconcile is now called Statements**, in the menu, the getting started
  checklist and the dashboard's "Card statements" widget, since what the page
  holds is card statements and their charges. Nothing in the ledger changes,
  and `hl` keeps its command names.
- **A budget line that feeds a bucket is paid from the bucket's account.** The
  form no longer asks for an account once a bucket is chosen; it says which
  account that is. A line saved earlier with a different account keeps it and
  says so, with a button to use the bucket's account instead. Lines with no
  bucket choose their account as before.
- **Income is typed per paycheck.** The Income form asks for each paycheck
  and works out the monthly total, saying how: every two weeks is 26
  paychecks a year, so 1,500 a paycheck is 3,250 a month, not 3,000. "A
  month" still takes a monthly total instead.

## [0.6.1] - 2026-12-22

### Added
- **Restore points.** The bottom of the History page lists the earlier copies
  of the ledger that its primary store kept: the last 20 saves on a folder,
  object versions on S3 (when the bucket has versioning on), and revisions on
  Google Drive. Preview what any one of them held, then put it back. Putting a
  copy back is a new save, so it can be undone the same way.
- **Change the passphrase, or make a new recovery code,** from the Encryption
  panel without turning encryption off. Other machines pick up the change the
  next time they open the ledger.

### Changed
- **Holdings fold by account.** Click an account's heading on the Holdings page
  to hide its holdings and keep just its total, or use Collapse all. Folded
  accounts stay folded on this computer.
- **History names a machine whose unencrypted history it left out**, by name
  and id, and offers to take it in anyway after explaining the risk. Opening
  the ledger on that machine is still the safer fix.
- When an S3 store refuses to list earlier copies, the message names the
  permissions the IAM policy is missing. [docs/STORAGE.md](docs/STORAGE.md)
  has an example policy.
- The README shows screenshots of the app.

### Security
- **Dependencies updated** to versions that include upstream fixes.

## [0.6.0] - 2026-12-22

A hardening and patching release. Updating is recommended for everyone.

### Security
- **Hardening across the app, the `hl` command line and the release
  process**, including stricter handling of stored data, safer limits on
  amounts, and tighter file permissions on Linux and macOS.
- **Dependencies updated** to versions that include upstream security fixes.

### Changed
- **`hl serve` needs at least one login before it starts.** Set
  `HL_SERVE_ALLOW` (or `--allow`) first. It now answers a narrower set of
  commands; [docs/CLI.md](docs/CLI.md#from-a-phone) lists them.

## [0.5.7] - 2026-12-21

### Added
- **Budget as a flow.** A new Flow view on the Budget page draws the month as
  a flow diagram: each income stream runs into one total, which splits into
  every budget type and then into its lines. Unallocated money, or a shortfall
  when the budget is bigger than income, shows as its own band. Hover any band
  or block for its amount and share of income. Click a type to roll its lines
  up, or click a line to edit it.

### Changed
- **Savings is now Buckets.** The tab is named for what it holds: buckets can
  divide a checking account as well as savings.
- Budget types take their pill colors in the order they are listed, so two
  neighboring types never share a color.
- **Trading looks like itself.** The Trading style now has larger, bolder type
  in a modern sans, graphite surfaces and a gold accent, so it no longer reads
  as a variation on Terminal. Terminal is unchanged.

### Fixed
- **The last row of a CSV import can be unchecked.** The list leaves room
  below its last row, so the scrollbar no longer covers that checkbox, and
  clicking anywhere on a row now checks or unchecks it.

## [0.5.6] - 2026-12-21

### Added
- **Planned draws.** The bills, premiums and subscriptions a budget line pays
  for can now be added, changed and deleted in the app: **Draws** on any line
  in the Budget tab. Each has an amount, a due date, and either one date or a
  repeat (weekly to yearly) with an optional end. Plans → Planning takes each
  one out of the bucket its line feeds when it falls due, as it already did
  for draws made in the plugin. Also `hl draws` and `hl draw add|set|delete`.

### Changed
- **American spelling on screen.** Settings → Appearance says Colors, and the
  theme editor, sponsor themes and other messages follow.

## [0.5.5] - 2026-12-21

### Changed
- **Every style is its own.** A sponsor style now brings a complete stylesheet
  of its own instead of being laid over a built-in style, so changing one
  style never changes another. The app checks each sheet and lets it restyle
  only itself.
- **Every style has light and dark.** Navy Study gains a light mode, and Plum
  Parlor and Walnut Bath gain dark ones; the light-or-dark switch now works
  with every style. Choose **Check for new themes and styles** once after
  updating to bring them in.

### Removed
- **The Finance style.** Terminal and Trading remain. Anyone using Finance
  moves to Terminal.

## [0.5.4] - 2026-12-21

### Added
- **AI Review**, under Plans. Connect Claude, OpenAI or Gemini with your own
  API key, or a local model through Ollama or LM Studio, and get a Financial
  Literacy score out of 100 with a score for each of six areas and the changes
  that would raise it most. The app works out the figures and the model judges
  them against a fixed rubric, so scores stay steady from run to run. Names of
  people, institutions, accounts and payees are replaced before anything is
  sent, and the whole request is shown before the first review. Reviews are
  kept in the ledger, so the score can be followed over time.
- **Settings → AI review**: the provider, model, keys (in the keychain), and
  an editable base prompt. See docs/AI-REVIEW.md.

## [0.5.3] - 2026-12-21

### Fixed
- **The ledger stays unlocked with a passwordless GNOME keyring.** Such a
  keyring is kept as a plain file, and re-reading it empties any value with a
  backslash in it, which every saved ledger key has; so 0.5.2 lost the key and
  asked for the passphrase again. Values are now saved in a form without one.
  Enter the passphrase once more after updating, and it stays.
- **A .deb install is offered updates again.** Since 0.5.1 the update list
  picked up the command-line tool's unsigned .deb instead of the app's, so the
  app's .deb was left out of it.

## [0.5.2] - 2026-12-21

### Added
- **Sponsor styles.** The sponsor pack can now hold styles as well as colour
  themes: a built-in style with its own type, text size, corners, spacing,
  line weight and headings. They come in with the same check, now **Check for
  new themes and styles**, and are offered under Style in Settings →
  Appearance. A style can bring its own colours, and one made for a single
  mode stays in it.

### Fixed
- **A ledger stays unlocked after a reboot on Linux.** The key was kept in the
  kernel keyring, which is emptied at every restart, so the passphrase was
  asked again each time. It now goes in the desktop keychain (GNOME Keyring or
  KWallet), as does the sponsor themes sign-in. A key unlocked since the last
  reboot moves there on its own; a machine with no desktop keeps it until
  reboot as before.

## [0.5.1] - 2026-12-20

### Added
- A **Sponsor** button in Settings → About, for anyone who wants to support
  the project. It opens the sponsor page in the browser.
- **Sponsor themes** in Settings → Appearance: sponsors sign in with GitHub
  once, then check for new and updated themes from the sponsor theme pack.

## [0.5.0] - 2026-12-20

### Added
- **A guide for a new ledger.** A ledger with nothing in it opens on a short
  guide: income, accounts (typed in or connected), a budget, then each
  account's cash put into buckets. Retirement, savings, goals and planning are
  offered at the end and can wait. Its balance goes into one bucket first and
  is moved out from there, so nothing typed in is lost.
- **Budget lines as a percent of income**, of every stream or the ones picked.
  The amount follows the income as it changes, and the history says when it
  moved. A saved template keeps the percent.

### Fixed
- Accounts, Holdings, Retirement, Savings, Income and Budget remember whether
  they were showing cards or a table, instead of going back to the default.

### Added
- **Split a charge across buckets.** In a statement, ⑂ beside a charge divides it
  between buckets: a Costco run can come partly out of Groceries, partly out of
  Gifts, and the rest out of everyday spending. Each part says how much and from
  where, and the last takes whatever is left. Settling draws each part from its
  own bucket, so a split never has to wait for one bucket to run dry. The parts
  are stored as ordinary charges sharing a `splitGroup`, so totals and older
  copies of the app read them correctly, and a bank charge that was split is
  still never imported twice.

### Fixed
- In Import charges, the dropdowns no longer spill over the labels and the
  "keep the bank's category" checkbox beside them; each setting's label now
  sits above it.
- Updating a .deb or .rpm install failed with "invalid updater binary format":
  the updater was handed the AppImage. Releases now publish signed .deb and
  .rpm updates, and a copy whose package tool is missing (a .deb's binary on
  Arch, say) says to update by hand instead.
- A computer's name kept reverting to "Linux PC" or "Windows PC", bringing
  the name-this-computer prompt back. A second copy of the app open at the
  same time, an older one still running during an upgrade for instance,
  wrote its own stale settings over the file when it saved any setting.
  Saving now changes only the settings that copy changed and keeps the
  rest from the file, the name included.

## [0.4.1] - 2026-11-21

### Added
- **Depth.** Panels, cards and widgets now stand off the page with soft
  shadows and a lit top edge. Menus and pop-ups float above them, fields sit
  recessed, and the chosen tab or toggle is raised. It works in every style,
  light and dark. Settings → Appearance → Depth picks Flat, Soft (the default)
  or Deep.
- **Colour themes** you make yourself: a light and a dark set of colours worn
  over any style, made in a live editor with colour pickers. They are kept in
  the ledger, so every computer has them, and can be exported as a small file
  and imported by someone else. See [docs/THEMES.md](docs/THEMES.md).
- A one-click light/dark switch beside Sync. Terminal now has a light mode too.

### Changed
- Appearance settings are split into Style, Light or dark, Depth and Colours,
  instead of one list of looks. The look each computer already had carries
  over.

## [0.4.0] - 2026-11-20

### Added
- Building and running on a Mac, for development: `tools/macos-install.sh`
  checks the toolchain and builds the app, `tools/release/macos.conf.json`
  supplies the bundle targets and the icon that the Windows and Linux
  configuration does not, and [docs/MACOS.md](docs/MACOS.md) covers the setup,
  what is not signed, and the differences from a supported platform. macOS
  remains outside the release matrix and a build there is unsigned. No
  application code changed.
- Two new looks beside Terminal, chosen in Settings → Appearance and kept per
  device: **Finance**, light and calm with large figures, and **Trading**,
  dense and technical. Each comes light, dark, or following the device's own
  setting. Terminal stays the default.

### Changed
- Settings is organised into sections, one open at a time: General,
  Appearance, Privacy, Storage, Security, Connections, Data and About. Each
  setting is a row with its explanation beside its control, and on/off
  settings are switches.

### Fixed
- A secret written to the keychain on macOS was reported as saved and was then
  gone, because `keyring` compiles in a backend per platform and only the
  Windows and Linux ones were asked for; without the host's backend it falls
  back to an in-memory store while still reporting a keychain as available.
  Any machine can now check its own with
  `cargo run -p ledger-config --example keychain-check`. Windows and Linux are
  unaffected.
- The Plaid key fields were each a few characters wide; they now stack one to
  a row.

### Removed
- The `kb/` claims and `tools/kb-check.sh` that ran them. `npm run check` is
  now the one gate before a pull request.

## [0.3.5] - 2026-11-08

### Fixed
- Editing a statement opens in a wide pop-up, so each charge's name, amount,
  bucket, who spent it and date all show on one row without scrolling, under
  column headings. In a narrow window the name takes a row of its own.
- Retirement plans, budget templates and the dashboard widget editor open
  wide too, so a long fund name, a template's details and the widget choices
  show without being cut off or scrolled. A bucket's holdings in its detail
  wrap rather than cut off.

## [0.3.4] - 2026-11-04

### Added
- Click a bucket on the Savings page to open it in detail: its growth a
  month from the daily snapshots (investments included), what is added to it
  and spent from it a month, the last month of movements, a month-by-month
  table and chart, the holdings invested in its name, the budget lines and
  goals tied to it, and charges waiting on open statements. Add, spend, move,
  set, edit and delete all work from there.

### Changed
- Edits open in a pop-up over the page instead of a box at the top of it, so
  editing something far down a list no longer means scrolling back up. This
  covers buckets, budget lines, income, goals, holdings and trades, accounts,
  statements and their imports, retirement plans, dashboard widgets, and every
  delete confirmation. Escape or × closes one without saving.

## [0.3.3] - 2026-10-26

### Added
- A bucket can be deleted, with × on the Buckets page or `hl bucket delete`.
  Only an empty one: a bucket's account holds exactly what its buckets hold,
  so one with money in it is refused until the money is spent or moved, and
  so is one with charges on an open statement. Its goals and budget lines are
  left without a bucket, and a settled statement that drew on it can no
  longer be undone.

## [0.3.2] - 2026-10-22

### Security
- TLS: rustls 0.23.46, rustls-webpki 0.103.16 and webpki-roots /
  webpki-root-certs 1.0.10, which stop trusting the compromised eMudhra
  (emSign) intermediates (CVE-2026-111943). Before, a certificate issued from
  one of them would have been accepted for S3, Plaid, Finnhub, Google Drive
  and the update check.
- Development only: Vite 7.3.7 (CVE-2026-112942/3/4/5/6) and source-map-js
  1.2.2 (CVE-2026-93749). Neither is in a release build.

## [0.3.1] - 2026-10-22

### Added
- Spending → By person: pick anyone to see what they spent in the chosen
  dates, their share of the whole, everyday against bucket-funded, open
  against settled, where it came from, their most frequent items, each month
  and each card, and every charge of theirs.
- Who spent a charge can be changed after its statement is settled, from
  "Who?" on the charge in Reconcile or Spending. It is the only thing a
  settled statement lets change: it moves no money, so the settle and its
  undo stand, and every spending figure follows the change.

### Changed
- Reconcile lists only open statements; "Show settled" brings back the rest.

## [0.3.0] - 2026-10-22

### Fixed
- A refund, return or statement credit on a card export, or from the bank, is
  now added to the statement as a negative charge, so the charges add up to
  the balance. Before, it was set aside with the payments and could not be
  ticked, and a credit typed on a statement was dropped when saved. A payment
  to the card is still left out: it pays the statement before. Settling gives
  a refund back to its bucket, or to the spending account, and the warning
  that a bucket is short counts the refund against its charges.

### Added
- `home-ledger-cli`: `hl` on its own, without the desktop app, as a .deb and a
  .tar.gz for Linux on x86-64 and ARM, for a machine with no desktop such as
  a Raspberry Pi.
- `hl serve` answers hl commands over HTTP for `tailscale serve` to put on
  your tailnet: a page for the phone, and `POST /api/run` for scripts and iOS
  Shortcuts. Only the Tailscale logins it is given are answered, and setting
  up and secrets stay at the machine's own terminal. The .deb runs it as the
  `hl-serve@` service.
- The History page shows a page at a time, 10, 25, 50 or 100 entries, kept
  on this machine. Clicking an entry opens it to show everything the one-line
  row cuts off: when, who and version, and each change on its own line.

## [0.2.11] - 2026-10-22

### Added
- Each statement on the Reconcile screen shows where its charges will be paid
  from: the everyday spending from the spending account it names, and the
  rest from the buckets, with a bar for the proportion.

## [0.2.10] - 2026-10-14

### Added
- Demo mode, in Settings → Privacy: every figure on every screen is made up
  from your ledger, record by record, so the screens look real and add up
  but no amount is yours. Edits change only the made-up copy and are thrown
  away; bank connections and imports wait until it is off. "New figures"
  makes up another set.
- Blur amounts, in Settings → Privacy: the real figures, blurred until the
  pointer is over them.

### Changed
- An account that keeps buckets now holds exactly the cash in them, worked
  out every time, so Fidelity Savings can no longer drift from its buckets.
  Every bucket edit moves its account: spends, paydays and their undo, adds,
  hand-set balances, moves and statement settles. Accounts without buckets
  keep the balance typed for them. Its balance cannot be typed in the
  Accounts popup, and a Plaid balance is shown against it with the gap rather
  than written over it.
- Settling a statement no longer asks where bucket money comes from; each
  bucket's own account follows it. Only everyday spending is taken from a
  chosen account, and not from one that holds only buckets. `hl statement
  new` drops `--bucket-source`.
- A spend larger than its bucket is covered like a statement: by the bucket's
  "when short" (another bucket, everyday money, or below zero), or as chosen
  in the spend panel or with `hl bucket spend --cover <bucket>` / `--short
  everyday|negative`. With neither, it is refused.

## [0.2.9] - 2026-10-07

### Changed
- Every bucket says which account its money is kept in, and spending from a
  bucket now takes the money out of that account too. A mortgage payment from
  the Mortgage bucket lowers Fidelity Savings by the same amount, in one edit.
  A move between buckets in different accounts moves the money between them.
  Paydays, adding and setting a balance still change only buckets. The Buckets
  screen shows each bucket's account and offers to set one for every bucket
  without one. Also `hl bucket link`.

## [0.2.8] - 2026-10-07

### Fixed
- **The Windows installer could erase your PATH.** On a PATH longer than 1024
  characters, installing or updating to 0.2.7 replaced the whole user PATH
  with the Home Ledger folder. The installer no longer touches PATH as text.
  `hl` adds or removes its one entry through the registry API, keeps every
  other entry and the value's type, refuses any other change, and saves the
  old value to `HKCU\Software\home-ledger\path-backup` first. If 0.2.7 erased
  your PATH, this does not bring it back: restore it from a backup, or rebuild
  it by hand.

### Added
- Bank connections through Plaid, with your own Plaid keys. A statement's
  import can fetch the card's charges from the bank, with clean merchant names
  ("Kroger", not "KROGER #920") and the bank's own words kept alongside. Linked
  accounts' balances are offered to accept. Nothing is written without being
  shown, a bank charge is never added twice, and bank edits are labelled
  "plaid" in the history. Also `hl bank` and `hl statement import --from-bank`.
  See docs/BANK-CONNECTIONS.md.
- Imports suggest each charge's bucket from where that merchant's charges went
  last, and each row can be given its own bucket.

## [0.2.7] - 2026-10-06

### Added
- `hl`, Home Ledger from the command line: every figure the app shows, every
  edit it makes, `--json` for scripts, `--dry-run`, and exit codes for
  automation. See docs/CLI.md. The Windows installer puts it on PATH and can
  add `ledger` as a second name for it.
- The change history records which program made each change (desktop, cli,
  mobile), the install, the version, and a script's `--via` label, and can be
  filtered by machine and program. A computer still on a default name is asked
  to name itself.
- Encryption, turned on in Settings with a passphrase. The ledger on every
  store, its shared history and snapshots, and the local files holding
  balances are encrypted; a recovery code opens them if the passphrase is
  forgotten, and each computer asks once then keeps the key in its keychain.

## [0.2.6] - 2026-09-30

### Added
- Payday buttons on the Savings page: "Add all" adds one paycheck of an
  earner's contributions to every bucket they fund, with an Undo.
- A warning when open statements together need more from a bucket than it
  holds. Settling one that is short asks where the rest comes from: another
  bucket, everyday spending, or letting the bucket go below zero. Each bucket
  can remember its answer.

## [0.2.5] - 2026-09-30

### Added
- Account sections open with the most accounts first, and Arrange puts them in
  any order. The order is kept in the ledger, so it lasts through updates and
  restarts and is the same on every machine.

## [0.2.4] - 2026-09-29

### Fixed
- The Linux AppImage opens on systems with a recent Mesa (current Arch, Fedora,
  Ubuntu 26.04). It carried its own old copy of libwayland, which a new Mesa
  cannot use, so the window crashed before it drew.

## [0.2.3] - 2026-09-29

### Added
- Clicking an account section's heading hides the accounts under it, and
  clicking again shows them. The heading keeps its count and subtotal.

### Changed
- Adding or editing an account opens a popup instead of a form at the top of
  the page.
- The Storage tab is now called Settings.

## [0.2.2] - 2026-09-29

### Fixed
- "Spent by" is a dropdown of the family's names, with "Someone else…" for a
  name not on the list. The suggestion box it replaces hid every name that did
  not match what it already said.

## [0.2.1] - 2026-09-29

### Added
- Import charges into an open statement from a bank or card CSV export. Columns
  and the sign of a purchase are worked out from the file and can be corrected;
  payments, refunds and charges already on the statement are left out; imported
  charges are attributed to All.
- Property and Vehicle accounts: what a home or car is worth, counted as an
  asset. Either can name the loan secured against it, and the Accounts page
  shows value, what is owed and the equity together.

## [0.2.0] - 2026-09-29

### Added
- Licensed under the Apache License 2.0.
- The savings page lists buckets largest first, in both views and in the
  "move into" choices.
- Accounts are grouped into one section per kind of account, each with its
  count and subtotal.
- Budget sections roll up and back when their heading is clicked, in either
  view.
- History actions are coloured by kind: create, add, update, remove and move
  each have their own colour.
- A new application icon.
- `CONTRIBUTING.md`, `SECURITY.md`, this changelog, and `tools/kb-check.sh`
  to run every kb claim.
- A Dashboard, and the app opens on it: net worth with its 30-day change,
  chosen buckets, accounts and goals, retirement, reconciliation, cash flow,
  available credit, holdings and spending, laid out and customized the way the
  plugin does it and stored in the ledger.
- A daily net worth snapshot, shared between machines, and an import for the
  plugin's `snapshots.json` under Storage.
- Goals: a target and the bucket behind it.
- Planning: every bucket carried forward to a chosen date.
- Spending: what the card statements itemise, by person, item, month, card
  and bucket, and what settling took out of the buckets. Family names are
  offered on a statement's "spent by".
- Budget templates on the Budget tab.
- Updates: the app checks GitHub for a newer release on launch, and under
  Storage → About, and installs it after checking its signature.

### Changed
- The tabs are grouped under Dashboard, Wealth, Cash flow, Plans and Ledger,
  each opening on hover or click.
- Dropdowns are drawn in the app's own dark colours instead of white.

### Changed
- The savings and accounts pages open in the card view.
- The live S3 test reads its bucket, region and profile from
  `LEDGER_LIVE_BUCKET`, `LEDGER_LIVE_REGION` and `LEDGER_LIVE_PROFILE`.

### Fixed
- A long name no longer runs over the edge of its card and across the next
  one.

## [0.1.1] - 2026-09-29

### Fixed
- A file store's compare-and-write is locked across app instances and
  processes, so two running copies cannot both write.
- The history import's dry run no longer writes anything.

## [0.1.0] - 2026-09-29

The first release: a desktop client for an existing ledger document, for
Windows and Linux.

### Added
- Nine screens: accounts, holdings, retirement, income, budget, savings,
  reconcile, history and storage, each list with a card and a table view.
- Storage on this computer, S3, Google Drive or a NAS share, with one primary,
  mirrors, and a durable outbox for edits made while the primary is
  unreachable. Every write is conditional.
- Credentials in the OS keychain, or read from an AWS profile at request time.
- Holdings with buy and sell, share prices from Finnhub, and price charts.
- Retirement plans, automatic top-ups and a projection to a target year.
- Statements that settle and undo exactly.
- A change history shared between machines through the primary store, each
  entry naming the machine that made it.
- Import of a ledger written by another client, and a one-off import of the
  prototype plugin's history.

[Unreleased]: https://github.com/kairos-tech-oh/home-ledger/commits/main
