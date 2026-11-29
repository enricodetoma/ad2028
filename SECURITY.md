# Security policy

## Reporting
Please report vulnerabilities privately through GitHub's **Report a vulnerability** (Security tab) instead of a public issue. Include steps to
reproduce and the affected component. You will get an acknowledgement as soon as the maintainer can; there is no bounty.

## Scope
* **The relay** (`server/`): authentication of hosts and seats, room isolation, size and rate limits, origin checks, the cloud-save endpoint.
* **Save and message parsing** in the core and the web client (malformed input must produce keyed errors, never panics or state corruption).
* **The site** (`web/`): the Content-Security-Policy, XSS through names or imported saves.
* Fog of war: any way for a guest to learn another seat's hidden information.

## Design notes relevant to security
* Tokens are 128-bit random values; the relay stores only SHA-256 hashes. Cloud saves are encrypted in the browser (AES-GCM, key derived from the host token).
* Guests are untrusted: the host validates every order and sends only a seat's own filtered view and events.
* The relay never parses game payloads and caps frame sizes and rates.
* Known limitation: anyone who obtains a seat token or host token controls that seat; tokens live in `localStorage` of the owner's browser.
