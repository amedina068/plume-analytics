# Changelog

All notable changes to this project are in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.10.2] - 2026-12-31

**This version has security corrections. Update as soon as possible.** Version 0.10.1 and earlier have the faults.

Before you update, make a backup. After you update:

1. On the account page, examine the list of API keys. Delete the keys that you do not know. The keys from before this version have no creator, and Plume does not delete them.
2. On the People page, cancel the open invitations that you do not know.
3. In the settings of each site, examine the addresses of the email reports and the alerts, and the currency.

If an administrator gets another role, Plume now deletes the API keys of this person. An integration that uses one of these keys stops.

### Security

- The dashboard shows each name that an event can have, also in the data that it already has. Before, one event could stop the dashboard.
- The API keys and the open invitations of an administrator stop when you delete this person or change the role.
- A new password stops each link for a new password that Plume sent before.
- A person who loses the access to a site no longer gets its email reports and alerts. Plume does not change the lists for the people who lost the access before this version.
- With OpenID Connect, a person with an email that the provider did not confirm must open the link of an administrator invitation to use it.
- The **Properties** report accepts each name of a property.
- A backup does not have the sessions. After you restore a backup, a person who logs in with a provider must log in again.
- The setup creates only one administrator.

### Fixed

- The settings accepted a currency code that does not exist, for example `PES`, and the revenue went away from the dashboard. Plume now refuses this code, and the field has a list of the currencies.
- The API refused a group such as `{ "any": [...] }` as the value of `filters`, and the documentation did not show that it needed a list. The API now accepts the two forms.
- A query of the API or of the MCP server by two of `day`, `week` and `month` gave impossible dates, for example `0208-16-01`. It now gets an error.

## [0.10.1] - 2026-12-30

### Changed

- `plume doctor` reports a problem if the newest backup in the bucket is more than one day old. Before, it showed the name of the backup and no problem.
- `install.sh --help` shows the default of each variable, and `--dry-run` prints the real steps.
- If the text of a filter has many values, you can change one of them, and the others stay.
- A menu of the dashboard tells a screen reader which item is selected.

### Fixed

- An error of one site stopped the email reports, the alerts, the deletion of old data and the totals of the other sites.
- A list of email addresses accepted incorrect addresses, for example `ana@.com`. You can now also separate the addresses with a semicolon.
- An email report showed `-0%`, `+1 points` and `1 visitors`.
- An error during a backup left a partial copy on the disk. An error during `plume export` left a CSV file that was not complete.
- `plume doctor` counted each file in the folder of the backups as a backup.
- `plume setup:url` said that the setup was complete when `APP_KEY` was empty.
- `install.sh` found a missing `PLUME_ENV_FILE` only after it stopped the old container.
- The code of the two-step login did not work with a space in the middle, for example `123 456`.
- After you added a property in Search Console, Plume did not find it for 50 minutes.
- The button "Copy" did nothing on a page with no HTTPS.
- If the network stopped, a form of the dashboard gave no message.
- After an update of the server, some parts of an open page did not load.
- An incorrect filter, date or comparison in the address broke the dashboard.
- If you opened the last point of the chart of an old period, the new period ended today.
- The calendar used the day of your computer, and not the day of the site.
- If a journey or a funnel had an error, its controls went away, and you could not go back.
- An upload that stopped had no button to remove it from the list.
- The deletion of an invitation cleared the form for a new invitation.
- A screen reader now gets the errors, the row names and the chart values that it did not get before.

## [0.10.0] - 2026-12-30

### Changed

- The dashboard has no side bar. One bar at the top has the site, the current visitors, the filters, the period and the menu of your account. The reports use the full width of the page.
- The numbers of the period are above the chart. Before, they were below it.
- To change the site, use the menu of the site name in the top bar. To see all the sites, use the logo or the menu of your account.

## [0.9.1] - 2026-12-30

### Changed

- The dashboard reads the number of current visitors each 10 seconds. Before, it read the number each minute. The number also loads again when you come back to the tab. The reports continue to load each minute.
- The dot of the current visitors pulses one time when the number changes.

## [0.9.0] - 2026-12-29

### Added

- The account page shows how to connect an AI agent to the MCP server, with the address of your server. After you create an API key, the command has the new key.

### Changed

- Your own server can send events for its visitors with no change of `TRUSTED_PROXIES`. For an event, Plume uses the first public address in `X-Forwarded-For`. The automatic HTTPS of `APP_DOMAIN` now keeps this header for the events. If Plume is behind your own Caddy, add the rule from [Install the server](README.md#install-the-server).

## [0.8.0] - 2026-12-29

### Added

- Regions and cities with no setup. The server downloads the free city database of DB-IP in place of the country database. After the update, the server does this at its first start. The file uses 125 MB of the disk. See [Locations](README.md#locations).
- The variable `GEOIP_CITIES`. The value `false` downloads only the countries.
- If Plume knows no region or no city, the dashboard tells you why. Before, the list had only the row `(not set)`.
- The settings of a site show the rejected events of the last 30 days, with the reason: bots, excluded addresses and pages, and events from before you added the site. Plume keeps only the numbers.
- An administrator sees the domains that send events, but that are not in Plume. A button adds the domain as a site.
- `plume backup:restore` lists the backups of the server and of the bucket. With a name, it downloads the backup, looks for damage and prepares it. The next start of the server uses it and keeps the old database.
- The menu shows the version of Plume. An administrator also sees when a newer version is available. The server asks GitHub for the newest version four times each day. To stop this request, set `UPDATE_CHECK=false`.
- The dashboard opens with the period, the comparison, the metric and the interval that you used last. The server keeps them with your account. Thus, they are the same on each device. Plume does not keep the filters or fixed dates.
- Each site shows its own icon. The server gets the icon from the site and keeps a copy. No other service learns the names of your sites.

### Changed

- The card of each site shows the visitors of today, the visitors of the 28 days before and a line with each day. Before, it showed the last 24 hours and it ignored the imported history.
- If a site has only imported data, the card and the dashboard tell you that the script did not send a visit yet.
- The chart is a line with a light area below it. A thinner gray line shows the comparison period, and a dotted line shows a period that is not complete. The cards of the sites also show a line.
- The server reads the location database from the disk. The database adds less than 1 MB to the memory of the server. In version 0.7.1, it added 8 MB.
- Plume does not store the district that DB-IP adds to the name of a large city.
- In the Docker image, the location database is the file `/data/dbip-lite.mmdb`.

### Fixed

- The chart by hour was empty for a day of the imported history, and the page gave no reason. The history has one total for each day and no hours. The dashboard now tells you this. If the day also has measured visits, the chart shows their hours.

## [0.7.1] - 2026-12-29

### Changed

- Plume uses Laravel for Rust 0.7.0. The framework now counts the wrong passwords. The limit is the same: five attempts in one minute for each email and network.

## [0.7.0] - 2026-12-29

### Added

- Countries with no setup: the server downloads the free country database of DB-IP at its first start and replaces it each month. An empty `GEOIP_DOWNLOAD` stops the download.
- "Forgot your password?" on the login page sends a link by email. The server needs SES or Resend for it.
- A second copy of the daily backups in a bucket of Amazon S3, Cloudflare R2 or another compatible service. See [Backups](README.md#backups).
- The command `backup:run` makes the daily backup now and copies it to the bucket.

### Changed

- If the server is behind Cloudflare and has a location database, the country of Cloudflare has priority.
- The country database adds 8 MB to the memory of the server.

## [0.6.1] - 2026-12-29

### Fixed

- If the session ends while you write in a form, the page stays open and keeps your text. Log in on a new page, then send the form again.
- On Android, the Back button closes an open menu or list. Before, it left the page.

## [0.6.0] - 2026-12-25

### Added

- Plume sends email with Amazon SES or Resend. Before, it had only Resend.
- People can log in with Google, Microsoft or a server with OpenID Connect. See [Single sign-on](README.md#single-sign-on).
- An administrator can require the two-step login.
- One dashboard for all sites, with the sum of the sites that you can open.
- Shared links: a person with the link reads the reports of one site with no account. You can embed the dashboard in another page.
- Journeys: see what the visitors do after a page or an event, or before it.
- Two more rules for a funnel: strict, and flexible.
- Notes on the chart, for example for the launch of a product. The API can add a note after each deployment.
- Revenue goals: an event can have an amount and a currency. The dashboard and the API show the total and the average revenue. The guests of a public dashboard do not see them.
- The API can add, change and delete sites and goals, and invite people. It needs an API key that can change the sites. The keys from before only read.
- The command `mail:test` sends a test email.

## [0.5.0] - 2026-12-25

### Added

- A site can exclude IP addresses and pages. Plume does not store their events.
- A site can keep its data for a number of months. The server deletes the older data. The default is no limit.
- The report of the campaigns says what a UTM tag is.

### Changed

- The daily backups are compressed, with the extension `.sqlite.gz`. See [Backups](README.md#backups) for the new restore command.

## [0.4.0] - 2026-12-25

### Added

- An API key can read only one site. The other sites do not exist for this key, also in the MCP server.
- The login can have a second step: a code from an authenticator app. Each person turns it on in the account page and gets eight recovery codes.
- You can rename a segment.

### Fixed

- The settings page follows a change of the part after `#` in the address.

## [0.3.1] - 2026-12-25

### Security

- A guest of a public site cannot stop the reports of the other people. The guests have two of their own turns, and a query has a limit of page goals and dimensions.
- A client cannot select the address that the event limit and the visitor ID use. Plume reads only the addresses that a trusted proxy saw. Cloudflare is a trusted proxy by default.
- An import stops at a row with more than 1 MB. Before, a small ZIP file could use all the memory. A site can have three open uploads.
- A very large number of days in a period gets a clear error.
- The login has a limit for each client, also when it tries many accounts.
- A new password ends the open link for a new password.
- A session ends after 90 days, not after 400 days.
- The guests of a public site do not get the names and the filters of the segments.
- An imported page cannot make a link to another host.
- The MCP server tells the agent that the names come from visitors. The email reports shorten long names.
- The container has no Linux capabilities, and the automatic HTTPS sends the HSTS header.

### Changed

- If your own server sends the events of the visitors, add its address to `TRUSTED_PROXIES`. See [docs/api.md](docs/api.md#store-an-event).

## [0.3.0] - 2026-12-25

### Changed

CAUTION: Change the script tags and the API clients when you install this version. The old names do not work.

- Plume has its own script, `plume.js`. The names `plausible.js`, `script.*.js`, `pa-<id>.js` and `birdhide.js` are gone. Attributes of the tag replace the file names, for example `data-local`.
- The attribute `data-domain` is now `data-site`, and the function `plausible(...)` is now `plume(...)`.
- An element sends an event with `data-plume-event="Signup"`, or with the class `plume-event=Signup`.
- Plume has its own API: `/api/v1/events`, `/api/v1/query`, `/api/v1/sites` and `/api/v1/sites/<domain>/current`. The rows of a report have names. See [docs/api.md](docs/api.md).
- The tools of the MCP server use the same new names.
- The automatic events are `Outbound link`, `File download` and `Form submission`. An import of Plausible gives them the same names.
- The list of imports shows each import, and you can delete an import together with its data.
- A link for a person with an account sets only a new password. It does not change the role or the sites.
- The dashboard explains the selected number, and shows the time zone of the site.
- The settings page tells when the server cannot send email.
- The list of open invitations shows the role and the sites.
- The commands `site:delete` with no confirmation and `export` to an existing file stop with an error.

### Fixed

- After a logout, the Back button does not show private pages. This protection needs HTTPS or `localhost`.
- On a phone, long names of sites, funnels and segments do not make the page wider. A tap on a row of a report filters the dashboard.
- The chart shows the exact first and last day of the period. Before, a chart by month ended on the first day of the last month.
- A screen reader hears the number of the selected period and filter. Before, it heard the previous number.
- The keyboard focus stays in the form after you remove a funnel step or create an invitation.
- The borders of the fields are easier to see.
- A double click on a deletion does not end on an error page.
- The settings page asks before you leave it with changes that you did not save.
- A wrong period in the address shows the default period, not an empty page.
- An invitation link that does not work tells why.
- A site needs a correct domain. Before, Plume accepted `-.-`.
- A request to the API with a broken JSON body gets a JSON error, not an HTML page. `plume --version` shows the version of Plume.

### Removed

- The Script ID of a site, and the option `--script-id` of `site:add`.

## [0.2.0] - 2026-12-24

### Added

- A benchmark for the CPU, the memory and the disk. See [docs/benchmarks.md](docs/benchmarks.md).
- Daily and monthly totals. The server builds them in the background, and the reports of long periods with no filter read them.
- Imports in the background, with their progress on the settings page. An import of a file continues after a restart. The limit of 3 million rows is gone, and a file can have 10 GB.
- The command `totals:build`, and the variables `BACKUP_KEEP` and `IMPORT_DIR`.

### Changed

- Birdhide has a new name: Plume Analytics. The image is `ghcr.io/amedina068/plume-analytics`, and the command is `plume`. See [the update from version 0.1.0](README.md#update-from-birdhide-010).
- The variables of `install.sh` start with `PLUME_`, and the header of a dropped event is `x-plume-drop-reason`.
- The dashboard has a new design. A side bar has the reports and the sites. The chart shows columns, with the comparison period behind them.
- The reports show the logos of the sources, the browsers and the systems. The server has the logo files.
- The dashboard uses the font Instrument Sans. The server has the font, so the browser sends no request to a third party.
- The reports count the visitors of each UTC day separately. The numbers are the same, and the reports of large sites are faster.
- A maximum of four reports read the database at the same time, so the events of the visitors do not wait for them.
- A report can use 120 seconds. The limit was 30 seconds.
- A backup needs less free space while the server writes it.

### Fixed

- The comparison of a day that is not complete stops at the same time of the day before.
- The bot filter finds more monitors, crawlers and screenshot services.
- The events API accepts an engagement time and a scroll depth with decimals.
- The deletion of a large site does not stop the events of the other sites. It also deletes the files that wait for an import.
- The search for the visit of an event, the number of current visitors and the list of sites read only the necessary rows.
- The export of a large site reads one month at a time, so it needs less memory.

## [0.1.0] - 2026-12-24

The first version.

### Added

- The script `birdhide.js`, with no cookies and no storage in the browser.
- The script names, the events API and the Stats API v2 of Plausible.
- The dashboard with sources, pages, locations, devices, goals, custom properties, funnels, filters and segments.
- A command menu (Ctrl+K or Cmd+K) that opens each site, period and page.
- A dashboard for phones, keyboards and screen readers, in a light and a dark theme.
- The import of Plausible exports and of Google Analytics 4 properties.
- The export of all reports to one CSV file.
- People with the roles viewer, editor and administrator, and access to selected sites.
- Search terms from Google Search Console.
- Weekly and monthly reports by email, and alerts for a traffic spike or a traffic drop.
- Daily backups, and the commands `backup` and `doctor`.
- An MCP server for AI agents.
- Compressed files and long-term browser caching, with or without a proxy.
- The Docker image for amd64 and arm64, with automatic HTTPS, and the install script.

[Unreleased]: https://github.com/amedina068/plume-analytics/compare/v0.10.2...HEAD
[0.10.2]: https://github.com/amedina068/plume-analytics/compare/v0.10.1...v0.10.2
[0.10.1]: https://github.com/amedina068/plume-analytics/compare/v0.10.0...v0.10.1
[0.10.0]: https://github.com/amedina068/plume-analytics/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/amedina068/plume-analytics/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/amedina068/plume-analytics/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/amedina068/plume-analytics/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/amedina068/plume-analytics/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/amedina068/plume-analytics/compare/v0.6.1...v0.7.0
[0.6.1]: https://github.com/amedina068/plume-analytics/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/amedina068/plume-analytics/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/amedina068/plume-analytics/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/amedina068/plume-analytics/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/amedina068/plume-analytics/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/amedina068/plume-analytics/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/amedina068/plume-analytics/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/amedina068/plume-analytics/releases/tag/v0.1.0
