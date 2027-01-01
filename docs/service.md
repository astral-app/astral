# astral service

The `astral-api` worker (`apps/service`) at `https://api.astral.llc` backs the astral Discord application and the astral GitHub App.

## Linked roles

Linked roles get their GitHub data from it. A member links Discord and GitHub once; the worker reads their merged pull requests in `astral-app/astral` and their GitHub Sponsors sponsorship of the `astral-app` organization, and reports five values:

- `addon_developer`: at least one merged change is under `packages/addons/` or `packages/catalog/`.
- `contributor`: at least one merged change is outside those folders. Someone can hold both.
- `sponsor`: they sponsor or once sponsored the `astral-app` organization or a maintainer in `.github/FUNDING.yml` on GitHub Sponsors (the organization's Open Collective listing), publicly or privately, monthly or once. It stays once it was seen, so an answer GitHub fails to give never takes the role away.
- `answers`: how many support questions they helped solve, for the Support role. It adds two counts:
  - threads in the `#support` forum opened by someone else where the opener reacted ✅ to one of their replies, or where the thread carries the `Solved` tag and they replied;
  - issues in `astral-app/astral` closed as completed that they commented on and did not open.
- `hours`: whole hours they spent actively using Discord with astral, for the usage ranks.

### Usage ranks

A member signed in to the astral cloud earns hours while Discord is on screen and in use: astral counts the time the app is in the foreground and its screen changed within the last 5 minutes, unless **Count My Hours** on the Sync page is off, and posts the minutes to `POST /v1/usage` every 15 minutes and when Discord leaves the screen. Shorter visits and time without a connection are kept in `uncounted-hours.toml` and sent later. The worker never credits more than the time since the previous one, and at most 24 hours a day. `GET /v1/usage` answers with the hours, the rank held and the next one; astral shows them on the astral cloud page. When a check-in crosses a rank, the worker pushes the new hours to Discord straight away. The table comes from `migrations/0005_usage.sql`.

| Rank | Hours | Colour |
| --- | --- | --- |
| Iron Rank | 100 | `#8A8D91` |
| Bronze Rank | 300 | `#CD7F32` |
| Silver Rank | 750 | `#C0C7D0` |
| Gold Rank | 1500 | `#F5C542` |
| Diamond Rank | 3000 | `#6FE3FF` |
| Transcendent Rank | 6000 | `#E8D7FF` |

A cron run every 15 minutes scans up to 6 changed `#support` threads and reads 3 open ones from the last 14 days again, since a ✅ changes nothing a thread list shows, registers the metadata and refreshes 3 linked members, so roles follow new merges and answers by themselves. Credits are kept per thread, so a ✅ taken back or a reply deleted drops the credit once the thread is read again. Only the newest 500 messages of a thread are read, and nobody loses credit in a longer one.

### Setup

1. Discord developer portal, the astral application (1578682798208852009):
   - OAuth2 redirect: `https://api.astral.llc/discord/callback`
   - General Information, Linked Roles Verification URL: `https://api.astral.llc/linked-roles`
2. The astral GitHub App in the astral-app organization, with user tokens that do not expire and the callback URL `https://api.astral.llc/github/callback`.
3. Secrets, with `CLOUDFLARE_API_TOKEN` set to a token with Workers Scripts, KV, D1 and Routes edit rights:

   ```bash
   for name in DISCORD_CLIENT_ID DISCORD_CLIENT_SECRET DISCORD_BOT_TOKEN GITHUB_CLIENT_ID GITHUB_CLIENT_SECRET; do read -rsp "$name: " value && printf %s "$value" | whizzler astral worker secret apps/service "$name"; done
   ```

4. Server Settings, Roles: on Addon Developer, Contributor and Sponsor, Links, add the astral app with its matching requirement. On Support, require Support answers of at least 3. Each usage rank is a hoisted role in its colour that requires Hours in astral of at least its hours.
5. The `#support` forum gets a `Solved` tag for moderators and openers to close answered threads, and its guidelines tell openers to react ✅ to the reply that fixed it.

## Timed workflows

GitHub starts scheduled workflows hours late or not at all. The same cron run therefore starts them itself (`src/workflows.rs`): `dependabot-merge.yml` every 15 minutes, `discord-pin.yml` and `beta.yml` every hour, and `discord-compat.yml` every six hours. The workflows keep their own schedules as a fallback, and their concurrency groups stop two runs from overlapping.

Both servers act on GitHub as the astral app (`crates/github-app`): they sign in with its private key and buy a token that lasts an hour. The app needs the repository permissions Actions: Read and write and Issues: Read and write. Create a key under the app's settings, Private keys, then give it to both servers:

```sh
whizzler astral worker secret apps/service GITHUB_APP_KEY < key.pem
whizzler astral worker secret apps/crash-intake GITHUB_APP_KEY < key.pem
```

Without the key each server logs an error on every try, and `GET /v1/workflows/timer` and `https://crash.astral.llc/v1/filing` answer `{"works": false, "key": false}`. The nightly run then only warns. It fails when a server has the key and still can't act on GitHub.

## Cloudflare's limits

The servers run on Cloudflare's free plan, whose daily limits once stopped them. `cloudflare-limits.yml` runs `whizzler astral worker limits` four times a day: it reads the account's usage from Cloudflare's analytics and keeps one issue open while something is over 70% of its limit. The bot's connection keeps one Durable Object awake all day, which takes 85% of the daily GB-seconds by itself, so that limit warns from 95%. `--dry-run` prints the usage without touching GitHub. It needs the same `CLOUDFLARE_API_TOKEN` as the deploys.

## Crash reports

`apps/crash-intake` answers `https://crash.astral.llc`. One Durable Object (`src/ledger.rs`) keeps every crash, so reports that arrive together are all counted. Twenty seconds after a new crash, or a known one in a new version, it opens an issue or comments on the one with the same fingerprint or the same frames. Every hour it reads which pull request closed a crash issue and records the first version with the fix, so phones can say that an update helps. Write "Fixed in #123" in a comment to name another pull request than the one that closed the issue.

## The bot

`apps/bot` is the astral bot, written with serenity and poise. It shows as online from a phone with `astral.llc/studio` as its custom status, answers "no" to every message with the word "ETA" in it in astral's own server, and has the commands `/addon`, `/install`, `/studio` and `/eta`. `vendor/serenity` is serenity 0.12.5 with one change: it signs in as Discord's iPhone app, which is what makes the status a phone.

It needs a process that keeps running, which a Worker can't be. `.github/workflows/bot.yml` publishes it as `ghcr.io/astral-app/astral-bot`. To run it, with the token in a file `bot.env` as `DISCORD_BOT_TOKEN=…`:

```sh
docker run --detach --name astral-bot --restart unless-stopped --pull always --env-file bot.env ghcr.io/astral-app/astral-bot
```

Once Discord has accepted its sign-in, the bot renews a lease with `POST /v1/bot/lease` every five minutes, signed in with its own token. While the lease lasts, 12 minutes, the stand-in below stays offline, so nobody gets two answers. A bot that stops gives the lease back with `DELETE /v1/bot/lease`, and the stand-in is online again at once.

### The stand-in

While the bot isn't running, the Worker keeps it online with the same status and the ETA answer, but without the commands. The bot shows as online from a phone, with `astral.llc/studio` as its custom status. The `Gateway` Durable Object (`src/gateway.rs`) holds its one connection to Discord's gateway, receives new messages of servers, and an alarm sends the heartbeats. The cron run starts it when it isn't running, for example after a first deploy. It connects at most every 2 minutes, well under Discord's 1000 sign-ins a day.

In astral's own server the bot answers "no" to every message with the word "ETA" in it (`src/eta.rs`). Reading messages needs the Message Content intent of the Discord app; when Discord refuses it, the bot stays online without reading any.

## Accounts and sync

Signing in exchanges a Discord OAuth code (scope `identify`) for a session token; sessions idle for 180 days are forgotten by the cron run. Requests carry `Authorization: Bearer <token>`.

- `GET /v1/account/oauth`: the client id, redirect URI and scopes the client authorizes with.
- `POST /v1/account/sign-in` with `{code, device}`: returns `{token, user}`. `device` is the device's model name, shown in the list of signed-in devices.
- `GET /v1/account/web`: the addon studio's sign-in, which redirects back with the token in the fragment.
- `GET /v1/account/me`, `DELETE /v1/account/session`: the signed-in user, and sign out.
- `GET /v1/account/sessions`: the account's sessions with `{id, device, created_at, used_at, current}`; `DELETE /v1/account/sessions/:id` signs one out and `DELETE /v1/account/sessions` every one but the caller's. Each answers with the list that is left. `device` comes from `migrations/0006_session_devices.sql` and is null for sessions opened before it. The last use is accurate to an hour.
- `GET /v1/account/data`: a copy of everything stored about the account: its row, sessions, sync document, studio workspace, pack files (their names and sizes) and share links, reviews, reported reviews, addons waiting for the phone, hours, linked GitHub name, badges and support threads. GitHub and Discord tokens and session hashes are left out. `DELETE /v1/account/data` deletes all of it and signs every device out. Replies the account wrote to other people's reviews hold only a name and stay, and Discord keeps the linked role until the member disconnects astral there. A maintainer's decision to hide a review is lost with the review.
- `POST /v1/account/installs` with `{kind, id}`: an addon page on the website asks the signed-in account's phones to install a marketplace addon. At most 20 wait at a time, each for a day, and it answers `409 no_phone` when only websites are signed in. `GET /v1/account/installs` lists what waits; astral reads it when Discord opens or comes back to the screen, shows the usual install question, and takes the addon off with `DELETE /v1/account/installs/:kind/:id` after either answer. The table comes from `migrations/0008_phone_installs.sql`.
- `GET`, `PUT`, `DELETE /v1/sync`: the sync document with its revision; a `PUT` naming a stale revision fails with `409 sync_conflict`. `document.themes` holds the themes a user made or imported; one from an astral too old to send them keeps what is stored. A store of settings over 64 KB, or a value in one nested more than 8 levels deep, is not taken: the cloud keeps the copy it had, and the answer names the store in `skipped`.

  A document may come sealed: a `PUT` then has `sealed` and no `document`, and the row stores `{"sealed":"…"}`. The phone encrypts the document with ChaCha20-Poly1305 under a key derived from a random 128-bit secret the service never gets, bound to the account and revision and padded to 4 KB steps. The service knows only the revision, size and time. The phone applies the size and nesting limits itself, with the same code from `crates/sync-format`. `GET /v1/sync?sealed=1` returns sealed data in `sealed`. Without that parameter the answer is `409 sync_sealed`, because an older astral would read the missing document as an empty setup. A readable `PUT` never replaces sealed data unless it says `unseal: true`, which the phone sends when its owner turns the lock off. `DELETE` works as before.

  A `DELETE` is remembered with the session that asked for it until a device syncs again on purpose, so another phone does not upload everything again by itself. For a session that began before the deletion, `GET` answers with `deleted: true` and a `PUT` fails with `410 sync_deleted`. The deleting session, one opened later, and a `PUT` with `restart: true` may start over. The table comes from `migrations/0010_sync_deletions.sql`; until it runs, deletions are not remembered.
- `GET /v1/sync/copies`: the earlier states of the sync document, newest first, as `{copies: [{revision, updatedAt, bytes}]}`, and `GET /v1/sync/copies/:revision` one of them in the form of `GET /v1/sync`. A `PUT` copies what it replaces when the newest copy is 20 hours old, when less than half of the data is left, or with `keep_copy: true`. An account has at most five. Copies are always sealed like the current document: a change between readable and sealed data deletes the others, and so does `DELETE /v1/sync`. To go back, a phone opens a copy and uploads it as a new revision, since sealed data only opens under the revision it was written for. The table comes from `migrations/0011_sync_copies.sql`, which has to run before the service is deployed.
- `GET`, `PUT`, `DELETE /v1/playground/workspace`: the addon studio's projects, sent as `collections`. `DELETE` also deletes the account's pack files and ends its share links.

## Files of studio packs

The pictures, fonts and sounds of packs made in the addon studio live in the R2 bucket `astral-studio-files`, apart from the bucket for build results. The studio puts a pack's files into a few larger ones, each named by the SHA-256 of what it holds, and lists those names in the addon's `stored` in the workspace. An account holds at most 100 MB in 2000 files of up to 16 MB. The tables come from `migrations/0009_studio_files.sql`.

- `POST /v1/studio/files` with `{files}`: which of these names the account doesn't hold yet, how many bytes it uses and how many it may.
- `PUT /v1/studio/files/:hash`: stores one file. R2 checks that the bytes match the name, and `413 storage_full` says the account has no room.
- `GET /v1/studio/files/:hash`: one of the account's files.
- `POST /v1/studio/shares` with `{document, files}`: shares a pack or bundle for 30 days and answers with `{id, expires_at}`. Sharing the same one again renews its link. At most 50 are shared at a time.
- `GET /v1/studio/shares/:id` and `GET /v1/studio/shares/:id/files/:hash`: the shared addon and its files, for anyone with the link.

A file that neither the workspace nor a running share link lists is deleted after two days, when the account next stores something or a cron run gets to it. Deleting the account deletes all of them.

The bucket must exist before the service that names it is deployed: `astral-studio-files`, private, without a public address.

## Ratings and reviews

- `GET /v1/addons/ratings`: every rated addon's `{count, average}`, kept in Cloudflare's cache for five minutes; marketplace cards show it next to the version.
- `GET /v1/addons/:id/reviews`: the addon's rating and its 50 newest reviews with author name, avatar, stars, text, time, the reviewed `version` and the addon author's `reply`. Hidden reviews are left out here and in the ratings.
- `PUT /v1/addons/:id/reviews` with `{rating, body, version}` (signed in): 1 to 5 stars and up to 1000 characters; one review per account and addon, replaced on edit.
- `DELETE /v1/addons/:id/reviews` (signed in): removes your review.
- `PUT /v1/addons/:id/reviews/:author/report` with `{reason}` (signed in): `spam`, `abuse` or `off_topic`; one report per account and review.
- `PUT /v1/addons/:id/reviews/:author/reply` with `{body}`: the addon author's public reply, an empty one removes it. The signed-in Discord account must be among the addon's `authors` in the published catalog, so addons from other repos get no replies.
- `GET /v1/reviews/reported` and `PUT /v1/reviews/reported/:id/:author` with `{hidden}`: reported and hidden reviews, and the decision on one, which clears its reports. Only for the accounts in `MODERATORS` in `apps/service/src/moderation.rs`. Someone whose review is hidden can't write another for that addon.

Each answers with the updated listing. A plugin's page in astral opens Ratings & Reviews, where a signed-in user picks stars, writes or edits a review and deletes it. Tapping a review opens it with Report, Hide on This Device and, for the addon's authors, a reply; maintainers find Reported Reviews at the end of any addon's reviews. The tables come from `migrations/0004_reviews.sql` and `migrations/0007_review_moderation.sql`.

## Pack pictures

The pictures of emoji packs and bundles live in the R2 bucket `astral-addon-pictures`, not in the GitHub Pages upload, which may hold 1 GB. A Cloud Connector rule of the `astral.llc` zone answers `/catalog/…/emoji/…` and `/catalog/…/animated/…` from it, so the addresses stay the same. The bucket is also readable at `https://files.astral.llc`.

`astral website pictures store` keeps it filled. It compares the pictures of the signed packs with the list in `catalog/pictures.txt`, sends what is missing and writes the list last. While the rule is off, the pictures also stay in the Pages upload.

`PUT /v1/addon-pictures/<path>` stores one picture. The caller proves itself with GitHub's OIDC token for the audience `https://api.astral.llc`; only `catalog.yml`, `beta.yml` and `release.yml` on main are accepted. The header `x-sha256` names the picture's digest, which R2 checks.

## Release recipes

`GET /v1/recipes/<file>` answers with the signed recipe of a release, such as `astral-0.86.0.ipa-recipe`, or its signature (`.ipa-recipe.sig`). The website and `astral sideload inspect` compare a signed app with it. GitHub does not let web pages read release files, and a recipe stays here after its release is deleted. Any website may read them.

`PUT /v1/recipes/<file>` stores one, with the same proof and `x-sha256` header as a pack picture. `astral store-recipes` sends them when a beta is published. They are kept in the bucket `astral-addon-pictures` under `recipes/`.

## Studio relay

`POST /v1/studio/relay` sends an addon's request for the studio when the browser blocks it (CORS) or cannot send its headers. The caller must be signed in, and gets 120 requests a minute. The request's address, method and headers travel as URI-encoded JSON in `x-relay-request`, the body as it is; the answer's status, address and headers come back in `x-relay-answer`.

Only public `https` names are reachable: no IP addresses, ports, local names, or astral's own hosts, and each redirect is checked again. Bodies are limited to 1 MiB each way. Cookies a server sets are dropped, and nothing is stored or logged.

## Homelab runners

`POST /v1/runners` with a GitHub Actions identity token of this repository and `{job, online, busy}` answers `{granted, ahead}`. One `Runners` Durable Object keeps the line: main's jobs go before pull requests, the longest waiting first. A granted job has 90 seconds to start before its runner is offered again, and a place in line is lost after a minute without asking. `runners.yml` asks every 10 seconds.

## Live rooms

`GET /v1/rooms/<room>` with `Upgrade: websocket` joins a room of 32 hexadecimal digits, which phones derive from an invite the server never gets. One `Room` Durable Object per room passes each text message on to the others as `{"event": "message", "from", "data"}`, and tells them who `joined` and `left` by a random name made for the connection. The first message is `{"event": "welcome", "me", "members"}`.

A room holds 16 members. A message may have 12 KB and a member may send 200 in 10 seconds; more closes the connection. Phones stop at 80 in any 10 seconds, so a slow network that delivers messages together never gets there. An address may join as often as the studio relay's limit allows. The connections hibernate, so a quiet room costs nothing, and nothing is stored or logged: not the messages, the names or the addresses. The object never receives the caller's address or headers.

## Studio server mirror

Every 15 minutes a second cron run reads the astral Discord server as `@everyone` sees it and stores one snapshot, which the addon studio's phone shows:

- the server's name, icon and counts, and the channels `@everyone` may view, in Discord's order, and whether it may write in them;
- the 40 newest messages of each text channel whose history `@everyone` may read, except age-restricted ones;
- the names, avatars and name colours of the people who wrote or are mentioned in them.

`GET /v1/studio/profile` returns the signed-in account's own Discord name, pictures, role colour and server tag, so the phone can show them instead of the demo profile.

`GET /v1/studio/server` returns the snapshot. Each run replaces it, so deleted messages disappear with the next one. Nothing is ever sent to Discord. Message text needs the Message Content intent on the astral application.

Accounts, sessions, OAuth state, sync documents, workspaces and reviews live in D1.

### Put the database back to an earlier minute

Cloudflare can put a D1 database back to any minute of the last days ([time travel](https://developers.cloudflare.com/d1/reference/time-travel/)). It always replaces the database itself; there is no way to restore into another one. Everything written after that minute is gone, also what other accounts did, so it is for damage that hit everyone. One account's synced data has earlier versions of its own.

1. Note the minute before the damage in UTC, and how many rows each table has now.
2. Look up the bookmark for that minute. An error here means the database can't go back that far, and nothing has changed yet.

   ```bash
   bunx wrangler d1 time-travel info astral-installs --timestamp=2027-01-01T20:25:00Z
   ```

3. Restore it. The answer names the **previous bookmark**: write it down, since restoring that one undoes this step.

   ```bash
   bunx wrangler d1 time-travel restore astral-installs --bookmark=<bookmark>
   ```

4. Count the rows again, and run `whizzler astral worker migrate apps/service`, since migrations from after that minute are gone too.

Practised on 2027-01-01 with a new database of 500 accounts and 500 sync documents: after deleting 480 of them, the restore took 1.1 seconds and brought back all rows, and the previous bookmark undid it. For the live database Cloudflare found a bookmark from 8 days before. Two things to know:

- A database younger than the minute you ask for answers "Requested time is before this database existed", and so did a one-minute-old one when asked for a moment 75 seconds after it was made. Take a bookmark with `time-travel info` before a risky change instead of relying on the time.
- Practise only on a database made for it, never on the live one.

`.github/workflows/servers.yml` deploys both workers from main once CI passed, each only when something it is built from changed. It needs a Cloudflare API token that may edit Workers Scripts, Workers Routes, D1 and Workers KV of the account, stored as the secret `CLOUDFLARE_API_TOKEN` of the `servers` environment; without it the workflow says so and deploys nothing.

```bash
gh secret set CLOUDFLARE_API_TOKEN --env servers --repo astral-app/astral
```

To deploy by hand, run `whizzler astral worker deploy apps/service`. It first runs the files in `migrations` that the live database does not list in `d1_migrations`, so a migration must also work for the old code; `whizzler astral worker migrate --dry-run apps/service` names them. Then it builds the wasm, its wasm-bindgen glue and a module shim in-process with `whizzler astral worker build`, uploads the script with the bindings from `wrangler.toml`, and sets its cron triggers and custom domains through Cloudflare's API. `--dry-run` prints the upload without sending it. The crash intake worker deploys the same way from `apps/crash-intake`.
