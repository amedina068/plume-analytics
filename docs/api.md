# API

With the API you can send events and read reports. The reports and their errors are JSON.

| Endpoint | Use | API key |
|---|---|---|
| `POST /api/v1/events` | Store a page view or a custom event | No |
| `POST /api/v1/query` | Read a report | Yes |
| `GET /api/v1/sites` | List the sites | Yes |
| `GET /api/v1/sites/<domain>/current` | Count the visitors of the last five minutes | Yes |
| `/api/v1/sites` | Add, change and delete sites. See [Manage the sites](#manage-the-sites). | Yes, with `--manage` |

An administrator creates an API key on the account page, or with `plume key:create <name>`. Send it in the header `Authorization: Bearer <key>`. A key can read all sites, or only one site: `plume key:create <name> --site example.com`. For a key of one site, the other sites do not exist.

For a monitor, use `GET /up`. It answers `200` when the server operates.

## Store an event

```sh
curl -i https://stats.example.com/api/v1/events \
  -H 'User-Agent: Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0.0.0 Safari/537.36' \
  -H 'X-Forwarded-For: 203.0.113.7' \
  -d '{"name": "Signup", "url": "https://example.com/welcome", "site": "example.com", "props": {"plan": "pro"}}'
```

| Field | Content |
|---|---|
| `name` | `pageview`, or the name of a custom event. The maximum is 120 characters. |
| `url` | The full address of the page. Plume keeps the path and the campaign tags. |
| `site` | The domain of the site in Plume. The default is the host of `url`. For more than one site, divide the domains by commas. |
| `referrer` | The address of the page before this one |
| `props` | An object with a maximum of 30 properties and 8000 bytes. The maximum of a name is 300 bytes, and the maximum of a value is 2000 bytes. Plume ignores lists and objects in it. |
| `revenue` | An object with the `amount` and the `currency` of a sale, for example `{"amount": 19.9, "currency": "USD"}`. A refund has an amount less than zero. |
| `interactive` | `false` for an event that is not an action of the visitor. The visit then stays a bounce. |

If your server sends the event, send the `User-Agent` and the address of the visitor. Without them, all visitors look like one visitor. Plume uses the first public address in `X-Forwarded-For`, and your server needs no key and no configuration in Plume. Thus, anyone can send an event with a false address, and also with a false page. Plume uses this address only for the statistics.

If Plume is behind another web server, that server must keep the `X-Forwarded-For` of the event and add the address of the sender at the end. See [Install the server](../README.md#install-the-server).

The answer to a valid event is `202`. If Plume did not store the event, the header `x-plume-drop-reason` tells you why:

| Reason | Cause |
|---|---|
| `unknown-site` | No site has this domain |
| `bot` | The user agent is a bot, or it is empty |
| `excluded` | The settings of the site exclude the address or the page |
| `no-visit` | An `engagement` event came without a page view |

The settings of the site show the number of events for each reason, but not the `no-visit` events. A rejected `engagement` event does not count, because its page view already counts.

One address can send 1200 events in one minute. After that, the answer is `429` with the header `Retry-After`. A body of more than 128 KB gets `413`.

## Read a report

```sh
curl https://stats.example.com/api/v1/query \
  -H "Authorization: Bearer $KEY" \
  -d '{
    "site": "example.com",
    "period": "28d",
    "metrics": ["visitors", "pageviews", "bounce_rate"],
    "by": ["source"],
    "filters": [["country", "is", ["MX", "US"]]],
    "limit": 10
  }'
```

```json
{
  "rows": [
    { "source": "Google", "visitors": 1797, "pageviews": 3821, "bounce_rate": 54 }
  ]
}
```

| Field | Values |
|---|---|
| `site` | The domain of the site |
| `period` | See [Periods](#periods) |
| `metrics` | `visitors`, `visits`, `pageviews`, `events`, `views_per_visit`, `bounce_rate`, `visit_duration`, `scroll_depth`, `time_on_page`, `percentage`, `conversion_rate`, `group_conversion_rate`, `revenue`, `average_revenue` |
| `by` | Optional. The dimensions that divide the report into rows. See [Dimensions](#dimensions). |
| `filters` | Optional. See [Filters](#filters). |
| `sort` | Optional. A list of metrics or dimensions of the query. A minus sign sorts from high to low, for example `["-visitors"]`. |
| `limit`, `offset` | Optional. The number of rows, with a maximum of 10000, and the number of rows to skip |
| `count` | `true` adds `count`, the number of all rows |
| `labels` | `true` adds `labels`, a list with each interval of the period |
| `compare` | `previous_period` or `year_over_year` adds `comparison`, the same report for the earlier period |

`revenue` adds only the amounts in the currency of the site. Plume does not convert money.

An unknown field gets an error, so a wrong name does not change a report silently.

### Periods

| Period | Days |
|---|---|
| `realtime` | The last 30 minutes |
| `today`, `yesterday` | One day |
| `24h` | The last 24 hours |
| `7d`, `28d` or another number of days | The days before today |
| `month`, `year` | From the first day of the month or the year until today |
| `last_month` | The last full month |
| `12mo` or another number of months | The full months before this month |
| `all` | From the first day with data until today |
| `2026-01-31` | This day |
| `["2026-01-01", "2026-01-31"]` | From the first to the last day |
| `["2026-01-31T08:00:00Z", "2026-01-31T09:59:59Z"]` | From the first to the last second. Each time needs a time zone. |

### Dimensions

| Group | Dimensions |
|---|---|
| Time | `minute`, `hour`, `day`, `week`, `month`, or `time` for the interval that agrees with the period |
| Page | `page`, `entry_page`, `exit_page`, `hostname` |
| Source | `channel`, `source`, `referrer`, `utm_source`, `utm_medium`, `utm_campaign`, `utm_content`, `utm_term` |
| Location | `country`, `region`, `city` |
| Device | `device`, `browser`, `browser_version`, `os`, `os_version` |
| Event | `event`, `goal`, `prop:<name>` |

A query can have only one of `day`, `week` and `month`.

The imported history has one total for each day. A report by `hour` or `minute`, or of a period without full days such as `24h` or `realtime`, does not include it.

### Filters

A filter is a list with a dimension, an operator and the values: `["page", "contains", ["/blog"]]`. The operators are `is`, `is_not`, `contains` and `contains_not`. A row matches if it has one of the values.

`filters` is a list, and a report uses all its filters together:

```json
{ "filters": [["page", "contains", ["/blog"]], ["country", "is", ["MX"]]] }
```

For other groups, use an object. It can be the value of `filters`, or an item of the list:

```json
{ "filters": { "any": [["source", "is", "Google"], ["country", "is", "MX"]] } }
```

`any` needs one filter to match, `all` needs each one, and `{"not": filter}` needs the opposite.

## List the sites

```sh
curl -H "Authorization: Bearer $KEY" https://stats.example.com/api/v1/sites
```

```json
{ "sites": [{ "domain": "example.com", "timezone": "UTC", "currency": "USD" }] }
```

## Count the current visitors

```sh
curl -H "Authorization: Bearer $KEY" https://stats.example.com/api/v1/sites/example.com/current
```

```json
{ "visitors": 12 }
```

## Manage the sites

These endpoints need an API key that can change the sites. Select this option on the account page, or run `plume key:create <name> --manage`. The other keys get a `403`.

| Endpoint | Body | Answer |
|---|---|---|
| `POST /api/v1/sites` | `{"domain": "example.com", "timezone": "UTC"}` | `201` with the site |
| `GET /api/v1/sites/<domain>` | | The site, its goals and its funnels |
| `PATCH /api/v1/sites/<domain>` | `{"timezone": "America/Mexico_City", "public": true, "currency": "USD"}`. Each field is optional. The currency is a code of ISO 4217. | The site |
| `DELETE /api/v1/sites/<domain>` | | `202`. The server deletes the site and all its data in the background. |
| `POST /api/v1/sites/<domain>/goals` | `{"path": "/thanks"}` | `201` with the `id` of the goal |
| `DELETE /api/v1/sites/<domain>/goals/<id>` | | `204` |
| `POST /api/v1/sites/<domain>/notes` | `{"text": "New version", "day": "2026-05-31"}`. The default day is today. | `201`. The chart shows the text on this day. |
| `POST /api/v1/sites/<domain>/invitations` | `{"email": "ana@example.com", "role": "viewer"}`. The role is `viewer` or `editor`. | `201` with a `link` for this person |

CAUTION: You cannot undo the deletion of a site.

The link of an invitation works one time, for seven days. A key of one site cannot add or delete sites. No key can invite an administrator, or change a person who has an account. If the site, the goal or the person exists, the status is `409`.

## Errors

An error is JSON: `{"error": "The site example.org does not exist."}`. The status is `400` for a wrong query, `401` for a wrong key, `403` for a key that only reads, and `404` for an unknown site. The errors of `/api/v1/events` are plain text.
