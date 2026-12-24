# TempMail API Specification

## Overview

TempMail is a temporary email service with two components:
- **HTTP API** (port 3000) - REST API for email management
- **SMTP Server** (port 25) - Email receiving server

Base URL:
- Production: `https://www.xelio.me`
- Local: `http://localhost:3000`

---

## Architecture

### Services

| Service | Port | Purpose |
|---------|------|---------|
| HTTP API | 3000 | REST API for email address and email management |
| SMTP Server | 25 | Receives incoming emails |

### Database Schema

**Tables:**

1. `email_addresses` - Stores created email addresses
   - `id` (UUID PRIMARY KEY)
   - `address` (TEXT, UNIQUE) - Full email address like `user@mail.kreyon.in`
   - `created_at` (TEXT) - Timestamp

2. `mail` - Stores received emails
   - `id` (UUID PRIMARY KEY)
   - `date` (TEXT) - Timestamp
   - `sender` (TEXT) - Sender email address
   - `recipients` (TEXT) - Recipient email address
   - `data` (TEXT) - Raw RFC 5322 email content

3. `quota` - Email limits per address
   - `id` (UUID PRIMARY KEY)
   - `address` (TEXT, UNIQUE) - Email address
   - `quota_limit` (INTEGER) - Max emails allowed (default: 1000)
   - `completed` (INTEGER) - Current email count

4. `user_config` - User settings with webhook URLs
   - `id` (UUID PRIMARY KEY)
   - `mail` (TEXT, UNIQUE) - Email address
   - `address` (TEXT) - Username part
   - `web_hook_address` (TEXT) - Webhook URL for notifications

5. `analytics` - Usage tracking counters
   - `id` (UUID PRIMARY KEY)
   - `event_type` (TEXT) - Event name
   - `event_count` (BIGINT) - Counter
   - `last_updated` (TEXT) - Last update timestamp

---

## HTTP API Endpoints

### Health Check

```
GET /
```

This is a liveness check and does not verify the database connection.

**Response (200 OK):**
```json
{
    "success": true,
    "data": "Temp Mail HTTP API is running",
    "error": null
}
```

`GET /readyz` returns `200 OK` only when PostgreSQL responds to a lightweight
query; otherwise it returns `503 Service Unavailable`. Use it for deployment
readiness checks.

---

### Create Email Address

Create a new temporary email address.

```
POST /api/emails
Content-Type: application/json
x-dashboard-token: <DASHBOARD_CREATE_TOKEN>
```

The header must match `DASHBOARD_CREATE_TOKEN`. A missing or wrong token returns
`401` and creates nothing. The public website sends it from its own server. The
browser does not have this secret.

**Request Body:**
```json
{
    "username": "testuser",
    "turnstile_token": "0.abc123..."
}
```

| Field | Type | Validation | Description |
|-------|------|------------|-------------|
| username | string | 3-32 chars, alphanumeric/hyphen/underscore, lowercase | Unique username for the email address |
| turnstile_token | string | optional unless `TURNSTILE_ENABLED=true` | Token from the Cloudflare Turnstile widget. May also be sent as the `cf-turnstile-response` header. |

**Human verification.** When the operator sets `TURNSTILE_ENABLED=true`, this
endpoint verifies the token against Cloudflare before creating anything.
Verification fails closed: if Cloudflare cannot be reached the endpoint returns
`503` rather than letting an unverified request through. Reads are never
challenged, so checking mail stays frictionless.

**Success Response (201 Created):**
```json
{
    "success": true,
    "data": {
        "address": "testuser@mail.kreyon.in",
        "created_at": "2026-04-25 09:36:38.040"
    },
    "error": null
}
```

**Error Response (400 Bad Request):**
```json
{
    "success": false,
    "data": null,
    "error": "Username must be 3-32 characters"
}
```

**Error Response (409 Conflict):**
```json
{
    "success": false,
    "data": null,
    "error": "Email address already exists"
}
```

**Error Response (403 Forbidden):** the Turnstile token was missing or rejected.
```json
{
    "success": false,
    "data": null,
    "error": "Human verification failed. Reload the page and try again.",
    "code": "turnstile_failed"
}
```

`code` is one of `turnstile_missing`, `turnstile_failed`, or
`turnstile_unavailable` (the last comes with `503`). It is omitted on every
other error response.

---

### List All Email Addresses

Get a list of all created email addresses with email count.

```
GET /api/emails
```

**Success Response (200 OK):**
```json
{
    "success": true,
    "data": [
        {
            "address": "testuser@mail.kreyon.in",
            "created_at": "2026-04-25 09:36:38.040",
            "email_count": 5
        }
    ],
    "error": null
}
```

---

### Delete Email Address

Delete an email address and all its emails.

```
DELETE /api/emails/:address
```

| Parameter | Type | Description |
|-----------|------|-------------|
| address | string | Full email address (URL encoded, e.g., `testuser%40mail.kreyon.in`) |

**Success Response (200 OK):**
```json
{
    "success": true,
    "data": {
        "message": "Email address deleted successfully",
        "address": "testuser@mail.kreyon.in"
    },
    "error": null
}
```

**Error Response (404 Not Found):**
```json
{
    "success": false,
    "data": null,
    "error": "Email address not found"
}
```

---

### Get Emails for Address

Retrieve all emails sent to an address.

```
GET /api/emails/:address
```

| Parameter | Type | Description |
|-----------|------|-------------|
| address | string | Full email address (URL encoded) |

**Success Response (200 OK):**
```json
{
    "success": true,
    "data": [
        {
            "id": "550e8400-e29b-41d4-a716-446655440000",
            "date": "2026-04-25 09:40:00.000",
            "sender": "<sender@example.com>",
            "recipients": "<testuser@mail.kreyon.in>",
            "data": "From: sender@example.com\r\nTo: testuser@mail.kreyon.in\r\nSubject: Hello\r\n\r\nHello World!"
        }
    ],
    "error": null
}
```

| Field | Type | Description |
|-------|------|-------------|
| id | string (UUID) | Unique email ID |
| date | string | Timestamp when email was received |
| sender | string | Sender's email address (with `<>`) |
| recipients | string | Recipient's email address (with `<>`) |
| data | string | Raw email content (RFC 5322 format) |

---

### Get Single Email

Retrieve a specific email by ID.

```
GET /api/emails/:address/:id
```

| Parameter | Type | Description |
|-----------|------|-------------|
| address | string | Full email address (URL encoded) |
| id | string (UUID) | Email ID |

**Success Response (200 OK):**
```json
{
    "success": true,
    "data": {
        "id": "550e8400-e29b-41d4-a716-446655440000",
        "date": "2026-04-25 09:40:00.000",
        "sender": "<sender@example.com>",
        "recipients": "<testuser@mail.kreyon.in>",
        "data": "From: sender@example.com\r\nTo: testuser@mail.kreyon.in\r\nSubject: Hello\r\n\r\nHello World!"
    },
    "error": null
}
```

**Error Response (404 Not Found):**
```json
{
    "success": false,
    "data": null,
    "error": "Email not found"
}
```

---

### Delete Single Email

Delete a specific email by ID.

```
DELETE /api/emails/:address/:id
```

| Parameter | Type | Description |
|-----------|------|-------------|
| address | string | Full email address (URL encoded) |
| id | string (UUID) | Email ID |

**Success Response (200 OK):**
```json
{
    "success": true,
    "data": null,
    "error": null
}
```

**Error Response (404 Not Found):**
```json
{
    "success": false,
    "data": null,
    "error": "Email not found"
}
```

---

### Get Statistics (Analytics)

Get usage statistics including total addresses, emails, webhooks, and event counts.

```
GET /api/stats
```**Success Response (200 OK):**
```json
{
    "success": true,
    "data": {
        "total_addresses": 100,
        "total_emails": 500,
        "total_webhooks": 25,
        "events": [
            {
                "event_type": "emails_received",
                "event_count": 450,
                "last_updated": "2026-04-26 10:00:00"
            },
            {
                "event_type": "email_address_created",
                "event_count": 100,
                "last_updated": "2026-04-26 10:00:00"
            },
            {
                "event_type": "emails_fetched",
                "event_count": 200,
                "last_updated": "2026-04-26 10:00:00"
            }
        ]
    },
    "error": null
}
```

| Field | Type | Description |
|-------|------|-------------|
| total_addresses | integer | Total number of created email addresses |
| total_emails | integer | Total number of emails received |
| total_webhooks | integer | Number of addresses with webhooks configured |
| events | array | List of tracked events with counts |

---

### Abuse Contact

`GET /abuse` serves a plain HTML page describing what Xelio is, how to report
abuse, and what evidence to include. `GET /.well-known/security.txt` publishes
the same contact in machine-readable form. Both are public and unauthenticated
on purpose: providers and reporters need somewhere to land.

---

### Request Inspector (admin)

Records recent requests so direct-to-API abuse can be attributed to an IP. Both
endpoints require `x-admin-token: $ADMIN_TOKEN`.

```
GET /api/admin/requests?limit=500&creates_only=true
GET /api/admin/requests/geo?limit=500&creates_only=true
```

`creates_only` defaults to `true` and filters to `POST /api/emails`. `limit`
defaults to 500 and is capped at 10,000 (the ring buffer size). The `geo`
variant adds `geo` per row (`country`, `countryCode`, `regionName`, `city`,
`isp`, `org`, `as`, `mobile`, `proxy`, `hosting`) from a 24-hour cache backed by
ip-api.com batch lookups.

**Success Response (200 OK):**
```json
{
    "success": true,
    "data": [
        {
            "at": "2026-10-28T05:06:09.772Z",
            "ip": "203.0.113.10",
            "method": "POST",
            "path": "/api/emails",
            "status": 201,
            "ms": 8,
            "user_agent": "python-requests/2.32.3",
            "geo": {
                "country": "Netherlands",
                "countryCode": "NL",
                "regionName": "North Holland",
                "city": "Amsterdam",
                "asn": "AS20773 Host Europe GmbH",
                "hosting": true,
                "proxy": false,
                "mobile": false
            }
        }
    ],
    "error": null
}
```

The human-readable UI is served at `GET /admin` and calls the `geo` endpoint
same-origin with the token held in browser storage.

---

## SMTP Server

The SMTP server receives emails sent to `@<MAIL_DOMAIN>` addresses.

### Connection

```
SMTP Server: <your-server-ip>:25
```

### SMTP Commands

Standard SMTP protocol:

```
EHLO <hostname>
MAIL FROM:<sender@example.com>
RCPT TO:<recipient@mail.kreyon.in>
DATA
<email content>
.
QUIT
```

### SMTP Response Codes

| Code | Meaning |
|------|---------|
| 220 | Service ready |
| 250 | Requested mail action okay, completed |
| 354 | Start mail input (send email content) |
| 421 | Service not available, closing transmission channel |
| 500 | Syntax error, command unrecognized |
| 501 | Syntax error in parameters or arguments |
| 550 | Requested action not taken (mailbox unavailable) |
| 452 | Requested action aborted (insufficient system storage) |
| 552 | Requested mail action aborted (message size exceeds limit) |
| 554 | Transaction failed |

### Limits

- **Max email size:** 2 MB (2,097,152 bytes) by default, configurable with `MAX_EMAIL_SIZE_BYTES` (accepted range 64 KiB - 25 MiB); larger messages are refused with `552`
- **Max recipients per email:** 100
- **Connection timeout:** 30 seconds
- **Max transaction time:** 5 minutes

### Email Validation

The SMTP server validates email addresses:
- Must contain `@`
- Cannot contain `..` (double dots)
- Must be less than 254 characters

---

## Webhook Notifications

When an email is received and the address has a webhook configured, a POST request is sent to the webhook URL.

### Payload

```json
{
    "version": 1,
    "otp": "123456",
    "mail": "testuser@mail.kreyon.in"
}
```

| Field | Type | Description |
|-------|------|-------------|
| version | integer | Payload version (always 1) |
| otp | string | 6-digit OTP extracted from email content (empty if none found) |
| mail | string | Recipient email address |

### OTP Extraction

The following patterns are searched in email content:
- `otp: 123456`
- `verification: 123456`
- `code: 123456`
- `passcode: 123456`
- Any standalone 6-digit number

### Webhook Configuration

Webhooks are stored in the `user_config` table. They can be set when creating email addresses via the SMTP server's configuration system (not via HTTP API currently).

---

## Background Jobs

### Email Cleanup

- **Schedule:** Daily at 2:00 AM UTC
- **Action:** Deletes all emails older than 1 day
- **Runs in:** HTTP API service

### Old Mail Cleanup (SMTP)

- **Schedule:** Every hour
- **Action:** Deletes emails older than 1 day
- **Runs in:** SMTP service

---

## Quota System

Each email address has a quota (default: 1000 emails).

- When quota is reached, new emails are rejected (silently dropped)
- Quota is tracked in the `quota` table
- Default quota limit: 1000 per address

---

## Response Format

All HTTP API responses follow this structure:

```json
{
    "success": true|false,
    "data": <result_data_or_null>,
    "error": <error_message_or_null>
}
```

| Field | Type | Description |
|-------|------|-------------|
| success | boolean | Whether the request succeeded |
| data | any | Response data (null on error) |
| error | string | Error message (null on success) |

---

## Rate Limiting (DDoS Protection)

- **Limit:** 200 requests per second per IP address
- **Burst:** Up to 250 requests
- **Status:** Enabled
- **Implementation:** tower-governor with a trusted-proxy-aware key extractor

The socket peer IP is used unless it matches an IP or CIDR in
`TRUSTED_PROXY_CIDRS`. For a trusted peer, the first valid `X-Forwarded-For`
entry or `X-Real-IP` is used. Configure only proxies that sanitize these headers;
with no trusted networks configured, forwarded headers are ignored.

---

## CORS

The API allows requests from:
- `https://www.xelio.me`

---

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| DB_HOST | (required) | PostgreSQL database host |
| DB_USER | (required) | PostgreSQL database user |
| DB_PASSWORD | (required) | PostgreSQL database password |
| DB_NAME | (required) | PostgreSQL database name |
| DB_PORT | 5432 | PostgreSQL database port |
| DB_SSLMODE | require | PostgreSQL SSL mode |
| TRUSTED_PROXY_CIDRS | (empty) | Comma-separated trusted proxy IPs/CIDRs |
| MAIL_DOMAIN | mail.kreyon.in | Domain for email addresses (xelio.me in production) |
| SMTP_PORT | 25 | SMTP server port |
| RUST_LOG | info | Logging level |

---

## Email Address Format

```
{username}@mail.kreyon.in
```

Examples:
- `testuser@mail.kreyon.in`
- `john-doe@mail.kreyon.in`
- `user_123@mail.kreyon.in`

Username rules:
- 3-32 characters
- Only lowercase letters (a-z), numbers (0-9), hyphens (-), and underscores (_)
- Automatically converted to lowercase

---

## Email Content Format

The `data` field contains raw email content in RFC 5322 format:

```
From: sender@example.com
To: user@mail.kreyon.in
Subject: Your Code
MIME-Version: 1.0
Content-Type: text/plain; charset=utf-8

Your verification code is 123456.
```

To parse:
1. Split by `\r\n\r\n` to separate headers from body
2. Parse headers individually
3. Use a library like `mailparser` for full parsing

---

## Usage Examples

### JavaScript/TypeScript

```javascript
// Create email address
const res = await fetch('http://localhost:3000/api/emails', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'x-dashboard-token': process.env.DASHBOARD_CREATE_TOKEN },
    body: JSON.stringify({ username: 'myuser' })
});
const { data } = await res.json();
// data.address = "myuser@mail.kreyon.in"

// Fetch emails
const emails = await fetch('http://localhost:3000/api/emails/myuser%40mail.kreyon.in');
const { data: emailList } = await emails.json();

// Get stats
const stats = await fetch('http://localhost:3000/api/stats');
const { data: statsData } = await stats.json();

// Delete email
await fetch('http://localhost:3000/api/emails/myuser%40mail.kreyon.in/550e8400-e29b-41d4-a716-446655440000', {
    method: 'DELETE'
});
```

### cURL

```bash
# Create email
curl -X POST http://localhost:3000/api/emails \
  -H "Content-Type: application/json" \
  -H "x-dashboard-token: $DASHBOARD_CREATE_TOKEN" \
  -d '{"username": "testuser"}'

# List emails
curl http://localhost:3000/api/emails

# Get emails for address
curl http://localhost:3000/api/emails/testuser%40mail.kreyon.in

# Get statistics
curl http://localhost:3000/api/stats

# Delete email address
curl -X DELETE "http://localhost:3000/api/emails/testuser%40mail.kreyon.in"

# Delete single email
curl -X DELETE "http://localhost:3000/api/emails/testuser%40mail.kreyon.in/550e8400-e29b-41d4-a716-446655440000"
```

### Python

```python
import os
import requests

# Create email
res = requests.post(
    'http://localhost:3000/api/emails',
    json={'username': 'testuser'},
    headers={'x-dashboard-token': os.environ['DASHBOARD_CREATE_TOKEN']},
)
address = res.json()['data']['address']

# Get emails
emails = requests.get(f'http://localhost:3000/api/emails/{address}')

# Get stats
stats = requests.get('http://localhost:3000/api/stats')
print(stats.json())
```

---

## Troubleshooting

### SMTP Connection Refused
- Verify port 25 is exposed
- Check if container is using `network_mode: host`
- Verify firewall allows outbound port 25

### Database Connection Errors
- Check DB_HOST, DB_USER, DB_PASSWORD environment variables
- Verify PostgreSQL is accessible
- Check SSL mode (requires `require` for SSL connections)

### Emails Not Received
- Check if sender MX records point to your SMTP server
- Verify DNS A record for SMTP server IP
- Check quota limits (emails silently dropped when exceeded)

### Webhook Not Firing
- Verify webhook URL is correctly stored in `user_config` table
- Check SMTP logs for webhook delivery errors
- Ensure webhook endpoint accepts POST requests