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
> Everything in Line Item, plus the supporter theme pack: a set of hand-made
> colour themes, light and dark, that you import in Settings → Appearance. And
> a thank you in the notes of the next release.

### $20 · Savings Bucket

> **Savings Bucket**
>
> Everything in Balanced Books, plus early access to test builds of new
> features before they are released, and a vote in the poll that decides what
> gets built next.

### $50 · Nest Egg

> **Nest Egg**
>
> Everything in Savings Bucket, plus one priority request: your next bug report
> or feature idea goes to the front of the queue. Bugs get fixed first; a
> feature is built if it fits the project, and if it doesn't, I'll tell you
> why.

### $100+ · Patron

> **Patron**
>
> Everything in Nest Egg, plus your choice of a 30-minute call to help set up
> your ledger (storage, bank connections, a budget that fits your household) or
> a colour theme designed for you. You're listed as a Patron in the app.
> Give any amount from $100.

## Delivering them

Every promise is used once and then done. Nothing is promised for life.

- **Supporters list:** add the name the sponsor gave to `SUPPORTERS.md`, under
  Patrons ($100 and up) or Supporters ($5 and up). Never use a name taken from
  the payment, and list no one who didn't ask to be. The app picks the list
  up at the next release.
- **Theme pack:** five themes, kept out of this repository so they stay a
  thank you rather than a download for everyone. They go in the sponsors-only
  repository below, linked from the $10 and higher tiers' welcome messages.
- **Release thanks:** a line in the next `CHANGELOG.md` section. Names only
  with permission, as above.
- **Early access and the vote:** Discussions in the sponsors-only repository
  below: a category for test builds, and a poll before each release.
- **Priority request:** labelled `sponsor-priority` when it is opened.
- **Call or custom theme:** arranged by message after the sponsorship.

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
through the Home Ledger GitHub App, then **Check for new sponsor themes** reads
`themes/` in the theme pack repository and adds new themes and updates changed
ones. Whether they may read it is GitHub's decision, so the open source code
gives nothing away.

- Each file's theme id is fixed by its file name, so renaming a file makes it a
  new theme. Removing a file leaves the theme with everyone who has it.
- The sign-in uses GitHub's device flow, which needs no secret in the app, and
  is limited to the theme repository. It is kept in the keychain and renewed
  when it runs out.
- The panel is hidden until `CLIENT_ID` in that file is set.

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
