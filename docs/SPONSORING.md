# Sponsoring

Home Ledger is free and complete for everyone. Sponsoring is a one-time thank
you: no tier unlocks a feature, and there are no monthly tiers. Each tier
includes everything below it.

This page is the record of what each tier promises and how it is delivered.
The text under each tier is what goes into GitHub Sponsors. A tier there has a
price and a description but no name field, so each description starts with
the tier's name in bold.

## The tiers

### $1 · Penny Jar

> **Penny Jar**
>
> A one-time thank you. Every dollar says this is worth building, and it is
> genuinely appreciated. GitHub adds a sponsor badge to your profile.

### $5 · Line Item

> **Line Item**
>
> Everything in Penny Jar, and your name on the supporters list, in the app
> under Settings → About and in the repository. Tell me the name or handle you
> want shown, or nothing at all if you'd rather not be listed.

### $10 · Balanced Books

> **Balanced Books**
>
> Everything in Line Item, plus the supporter theme pack: hand-made colour
> themes, light and dark, and styles that change the type, corners and spacing,
> all brought in from Settings → Appearance. Every theme and style ever made is
> included, and every new one as the pack grows: one payment, no renewal. And a
> thank you in the notes of the next release.

### $20 · Savings Bucket

> **Savings Bucket**
>
> Everything in Balanced Books, plus early access to test builds of new
> features before they are released, and a vote in the poll that decides what
> gets built next.

### $50 · Nest Egg

> **Nest Egg**
>
> Everything in Savings Bucket, plus one priority feature request: your next
> idea goes to the front of the queue. It is built if it fits the project, and
> if it doesn't, I'll tell you why.

### $100+ · Patron

> **Patron**
>
> Everything in Nest Egg, plus your choice of a 30-minute call to help set up
> your ledger (storage, bank connections, a budget that fits your household) or
> a colour theme designed for you. You're listed as a Patron in the app.
> Give any amount from $100.

## Delivering them

Every promise is used once and then done, except the theme pack: it includes
every theme and style, past and future, for as long as Home Ledger is made.
Nothing is promised for life; what happens at the end is promised below, in
[If the project ends](#if-the-project-ends).

- **Supporters list:** add the name the sponsor gave to `SUPPORTERS.md`, under
  Patrons ($100 and up) or Supporters ($5 and up). Never use a name taken from
  the payment, and list no one who didn't ask to be. The app picks the list
  up at the next release.
- **Theme pack:** colour themes in `themes/` and styles in `styles/`, kept
  out of this repository so they stay a thank you rather than a download for
  everyone. They go in the sponsors-only
  repository below, linked from the $10 and higher tiers' welcome messages.
- **Release thanks:** a line in the next `CHANGELOG.md` section. Names only
  with permission, as above.
- **Early access and the vote:** Discussions in the sponsors-only repository
  below: a category for test builds, and a poll before each release.
- **Priority feature request:** labelled `sponsor-priority` when it is
  opened. It applies to feature ideas only. Bugs are fixed by severity and
  planned work for everyone, never by sponsorship, so a sponsor's bug report
  is triaged like any other.
- **Call or custom theme:** arranged by message after the sponsorship.

## If the project ends

Home Ledger may one day stop being worked on. If it does, it ends like this,
so nobody who uses it or gave to it is left stranded:

- **A final release with every sponsor theme and style built in.** They then
  need no sign-in, no private repository and nothing else that could break.
- **The theme pack goes public** in the main repository, under Apache-2.0 like
  the app. Sponsors paid to keep the project going; at its end, what they
  funded goes to everyone.
- **Nothing is deleted.** The repositories are archived as read-only: the
  code, issues, changelog and installers stay where they are.
- **Your ledger stays yours.** It lives in storage you chose, and themes and
  styles already brought in are kept inside it. Before the final release, the
  ledger's format is documented in full, so it can be read without the app.
- **A last notice** in the final release and the README: which version is
  final, what keeps working, and that no more fixes will come, security fixes
  included.

The licence already lets anyone fork the project and carry it on, and nothing
here stands in the way of that.

For sponsors who still have access when the end comes, one-time collaborators
included, the private repository stays readable until the final release is out.

## The sponsors-only repository

GitHub Sponsors has no discussion board of its own. Instead a tier can grant
access to a private repository, and GitHub invites each new sponsor to it and
removes them when the sponsorship ends. That repository holds the theme pack,
and its Discussions hold early access and the vote.

- It must be **private and owned by an organization** (a free one is enough)
  that this account administers. A repository owned by a personal account
  cannot be attached.
- A one-time sponsorship ends after its period, and GitHub then removes the
  access. Someone who gave once keeps what they were promised, so add them as
  a collaborator by hand; GitHub leaves collaborators added by hand alone.
- Each tier's **welcome message**, shown after payment and in the welcome
  email, says where to find their reward and asks the $5 and higher tiers
  what name, if any, to list.

## Sponsor themes in the app

Settings → Appearance has a **Sponsor themes** panel
(`crates/ledger-app/src/sponsor_themes.rs`). A sponsor signs in to GitHub once
through the Home Ledger GitHub App, then **Check for new themes and styles**
reads `themes/` and `styles/` in the theme pack repository and adds new ones
and updates changed ones. Whether they may read it is GitHub's decision, so the
open source code gives nothing away. A pack without a `styles/` folder simply
has no styles yet.

- Each file's id is fixed by its file name, so renaming a file makes it a new
  theme or style. Removing a file leaves it with everyone who has it.
- Colour themes are listed under Colours; styles under Style, in a "Sponsor
  styles" group. A colour theme can be worn with any style.
- The sign-in uses GitHub's device flow, which needs no secret in the app, and
  is limited to the theme repository. It is kept in the keychain and renewed
  when it runs out.
- The panel is hidden until `CLIENT_ID` in that file is set.

### Writing a style

A style is two files in `styles/`: `name.json` with its name, shape and
colours, and `name.css` with its rules. Each style is a complete look of its
own, so changing one never changes another, and every style has a light and a
dark mode, switched like any other.

```json
{
  "homeLedgerStyle": 1,
  "name": "Ledger Paper",
  "shape": {
    "font": "serif",
    "size": 15,
    "corners": 150,
    "density": "roomy",
    "lines": 1,
    "headingCase": "upper",
    "headingWeight": 600
  },
  "light": { "ground": "#f3ece0", "text": "#2e1520" },
  "dark": { "ground": "#1d1117", "text": "#f1e6dc" }
}
```

| Field | Values |
| --- | --- |
| `font` | `mono`, `sans`, `humanist`, `geometric`, `serif`, `rounded` |
| `size` | text size in pixels, 11 to 18; everything sized in rem follows it |
| `corners` | rounding as a multiple of the sheet's, as a percent, 0 (square) to 300 |
| `density` | `compact`, `regular` or `roomy`: padding and gaps in the shared layout |
| `lines` | border width in pixels, 1 or 2 |
| `headingCase` | `upper` or `normal` |
| `headingWeight` | 300 to 800, in hundreds |
| `light`, `dark` | colours, with the same tokens as a colour theme; both are needed |

The sheet is plain CSS in which every selector starts with `:style`, for
example `:style .panel { … }` or `:style[data-mode="dark"] { --text: #eee; }`.
The app rewrites `:style` to `:root[data-theme="<the style's id>"]`, so the
rules apply only while that style is worn. It refuses the whole style if the
sheet has any selector that starts anywhere else, any @-rule but `@media`
(one level deep), an `@import` or `@font-face`, a `url()` holding anything but
an inline SVG, a backslash escape, or more than 64 KB. A colour theme chosen
under Colours still wins over a style's own colours.

The shape and colours are cleaned as before: a value outside the table is
dropped rather than refused, and fonts come from a fixed list of families
already on the computer. A style without a sheet, written for 0.5.4 or earlier,
still loads, laid over Terminal or Trading as its `base` names. The scoped sheet
is kept in the ledger with the style, and checked again every time the ledger
is read. `tools/check_themes.py` in the pack runs the same checks before a
style is added.

### Creating the GitHub App

In the organization: Settings → Developer settings → GitHub Apps → New GitHub
App.

1. **Name:** anything not yet taken on GitHub, such as "Home Ledger Sponsor
   Themes". **Homepage URL:** the public repository.
2. Leave **Callback URL** empty and **Request user authorization (OAuth)
   during installation** off. Tick **Enable Device Flow**.
3. Under **Webhook**, untick **Active**.
4. **Repository permissions → Contents: Read-only.** Nothing else.
5. **Where can this GitHub App be installed?** Only on this account.
6. Create it. Leave user token expiration on. No client secret or private key
   is needed; do not generate either.
7. **Install App** → the organization → **Only select repositories** →
   `home-ledger-sponsor-theme-packs`.
8. Put the **Client ID** (it starts with `Iv`) in `CLIENT_ID`.

## Setting up GitHub Sponsors

The Sponsor button in the app opens `https://github.com/sponsors/kairos-tech-oh`
(`SPONSOR_URL` in `src-tauri/src/updates.rs`), and `.github/FUNDING.yml` puts
the same button on the repository. In the Sponsors dashboard, create the six
tiers above as one-time tiers, with $100+ allowing a custom amount, and no
monthly tiers.
