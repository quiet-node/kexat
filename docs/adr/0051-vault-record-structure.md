# ADR 0051: Vault record structure: records are data only and each secret is bound to its place of use

## Status

Accepted 2026-12-12 (maintainers; PRD PD-93); proposed 2026-12-11. It folds in the maintainers' decisions of 2026-12-11 (PRD PD-62, PD-67, PD-68, PD-72 to PD-74, PD-86) and the technical lead's rulings of the same day, which maintainers may revisit (PD-77, PD-79 to PD-81, PD-83). Pending spikes SA/S-11, for the website login and passkey rows only, which are not built until it passes; the rest of the record structure has no gating spike of its own. No claim that depends on a spike is made until it passes. Lifts the record structure out of the SA 5.1 entity table into one home; every field that was new relative to SA 5.1 is marked proposed and is accepted with this ADR. Holds the owner setting for the starting level of records an agent created (PD-68), which covers everything an agent creates (PRD PD-72, answering OQ-79). The candidate fields (OQ-70), Free website logins and passkeys against PD-11 (OQ-82) and what "pending" means for a record an agent created (OQ-62) are settled by PD-81, PD-80 and PD-83; the generated value on an existing record stays open as OQ-84, and a second agent-created record for a covered place as OQ-86. The passkey signing algorithm stays open and waits for its own ADR against ADR 0045. Amended 2026-12-12 (see Amendment, the rulings of 2026-12-12): with the starting-level setting on, an API key an agent created is usable at once at the host it recorded, frozen at creation (PRD PD-88), and a passkey an agent creates needs no Touch ID and starts at Free (PRD PD-89); the interim exceptions for OQ-91 and OQ-93 no longer hold. Amended 2026-12-13 (see Amendment, owner passkey registrations): with the starting-level setting on, a passkey the owner registers through the bridge also starts at Free with no Touch ID, a stated limit, and the owner window warns of it when the owner turns the setting on (PRD PD-94). Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 every record is Free, its host and each secret's blind or visible mark are fixed at save, and a deleted record keeps every version and can be restored. Amended 2026-12-22 (see Amendments; each Proposed, pending the PRD question named): the type `environment_value` (PRD OQ-174); what an import match shows (PRD OQ-143); the kind as an agent-readable field (PRD OQ-157); what an agent may learn of a deleted record (PRD OQ-159); the username of a website login in 0.1 (PRD OQ-160); the version number, and the name in each version (PRD OQ-161); the name joins the open payload serialization (PRD OQ-161). Amended 2026-12-23 (see Amendment, serialization of the version payload in 0.1; Proposed, pending PRD OQ-143, OQ-160, OQ-161 and OQ-174): version 1 of the payload, with its version byte, the item type, the name and the fields of each 0.1 type. Amended 2026-12-24 (see Amendment, a login with no password; accepted by the maintainers, PRD PD-135): a call that needs the password of a login that has none is refused with `unsupported`, only after the checks of SA 4.4 steps 1 to 7 have passed; one test vector is added to the payload list. Amended 2026-12-24 (see Amendment, the canary item of setup; Proposed, accepted only with the amendment of 2026-12-23 on the version payload and with the ADR 0016 amendment of 2026-12-24 on the canary item): item type 9 and the fixed 24-byte payload of the canary item, and what the canary check of setup, restore and migration compares; the same check before each backup, which also waits for PRD OQ-173; no agent request can name or create the item. Amended 2026-12-24 (see Amendment, an edit raises the version number; accepted 2026-12-24 by the CTO session, PRD PD-148): for 0.1 an accepted edit of a record raises its version number; whether an agent can read the number, which fields an edit may change and what a version holds of the name stay Proposed, pending PRD OQ-161. Amended 2026-12-27 (see the notes on empty texts and on an import row with a new value; Proposed): an empty username is stored as absent, an empty name is refused, and an import replaces only what the owner ticks (PRD PD-163). Amended 2026-12-30 (see Amendment, the fifth field of the associated data; Proposed with the ADR 0013 amendment of 2026-12-22 on the byte layout): rule 2 names four of the five fields. Amended 2026-12-30 (see Amendment, the kinds of a record and the edit of a record; PRD PD-178 and PD-179): 0.1 has no `environment_value`; an agent can read the version number; each version holds the name; no notes and no custom fields in 0.1. The bytes of the version payload stay Proposed. Amended 2026-12-30 (see Amendment, the stored numbers of two fields and the state of a version; accepted 2026-12-30 by the CTO session, PRD PD-112): `created by` and `origin` get numbers, and a version in 0.1 has no stored state. Note 2026-12-30 under "Decoding" (Proposed): the order of the checks and which faults share one error. Amended 2026-12-30 (see Amendment, who made a value in 0.1 and the agent-exposed flag; accepted 2026-12-30 by the CTO session, PRD PD-112): 0.1 stores no agent-exposed flag. Item 4 is Proposed: whether 0.2 sets the flag on the `login` and `api_key` versions from 0.1 is PRD OQ-212. Note 2026-12-31 under "Change deltas": a refused delta ends the chain only as ADR 0015 says, which also says what is named as lost.

## Date

2026-12-11

## Context and problem

The shape of a vault record is spread over several texts: the Item, Item version and Place of use rows of SA 5.1, the per-version value seal of ADR 0013 and the K_val derivation of ADR 0016 (SA 5.2), the `create_secret` arguments of SA 4.5, the injected header rule of SEC 4.8 and ADR 0020, the owner-only rules of PD-08, PD-10, PD-12 and FR-45, and the import mapping in SA 6.2 step 10 and PRD OQ-58. No text says which fields each type of secret has, which of them sit inside the sealed payload, and which an agent can ever see.

On 2026-12-11 the maintainers decided that a vault record is plain data and is never executed or interpreted as code; nothing stored in a record can read other records or trigger an action; and the structure of a record is its own decision, researched thoroughly: at least a type, the secret itself, and the real, official address of the server the secret may be sent to (PD-62). The courier of ADR 0050 receives exactly the fields a job needs, so the record must say which fields those are. The question is what a record holds for each type in the first release, which rules bind every field, and which further fields are worth adding.

## Requirements and constraints

- PD-62 (records are data only), PD-59 (the courier receives one value and the recorded destination and injection point; saving a record never goes through the courier), PD-08 (agents change only a value; place, level, label and hand-over are owner-only; an agent-supplied place is unused until the owner approves it), PD-10 (agents learn only the name and level of matching Free and Ask secrets), PD-12 and FR-45 (cards, notes, identities and custom fields owner-only), PD-25 and ADR 0020 C-4 (exact API host, no subdomains), PD-39 and OQ-61 (owner-only SSH keys), PD-21 and FR-28 (versions kept), ADR 0028 (agent write limits), ADR 0037 (owner actions with Touch ID bound to the change).
- No custom cryptography: the value seal and key hierarchy stay exactly as ADR 0013 and ADR 0016 define them (AGENTS.md section 3 rule 1).
- Every byte an agent or an import supplies is hostile; parsing of agent- and import-supplied structured data runs in the helper (ADR 0004).
- PD-66 (passkeys in the first release through the browser extension, the vault holding the key), PD-67 (signup saves a pending version before the fill; a username is required), PD-68 (Ask by default for records an agent created; one owner setting starts them as Free; no other switch), PD-06 (an owner action that gives agents more needs Touch ID).
- Path or method scope and signing schemes beyond SSH and passkeys are roadmap items, on demand (PD-70); this ADR does not add them.
- PRD PD-72 to PD-74 and PD-86 (maintainers) and PD-77, PD-79 to PD-81 and PD-83 (technical lead), third round, 2026-12-11: the PD-68 setting covers everything an agent creates (maintainers, answering OQ-79); a signup that matches an existing record (maintainers, answering OQ-76); passkey creation by an agent with one Touch ID (maintainers, answering part of OQ-80); and the technical lead's rulings, which maintainers may revisit, on what "pending" means for an agent-created record (OQ-62), Free website logins and passkeys against PD-11 (OQ-82), username comparison and signup re-fill (OQ-83), the candidate fields (OQ-70) and imported passkeys (rest of OQ-80).

## Options considered

1. **Leave the structure inside the SA 5.1 table (status quo).** No new document, but the fields stay scattered and the courier hand-off of ADR 0050 has no single definition of what a job may contain.
2. **One ADR that holds the record structure: a closed set of types, each with typed fields, and six rules that bind every field (chosen).**
3. **Open, owner-defined item types and templates** in the manner of general password managers, which offer many item categories (VERIFIED, https://support.1password.com/item-categories/, 2026-12-11). Rejected for agent-usable records: each new type would need its own placement, owner-only rules and parsing. Owner-only custom fields (FR-45) already hold free-form data.
4. **Records with behaviour:** pattern matching on addresses (regular expressions, prefix matching), URL or header templates that expand other fields, fields that reference other records. Rejected by PD-62: they make stored data choose code paths. Bitwarden itself warns that its "Starts with" and "Regular expression" match modes "can be quite dangerous if used incorrectly" (VERIFIED, https://bitwarden.com/help/uri-match-detection/, 2026-12-11).

## Trade-off analysis

A closed set of types with typed fields is less flexible than a general password manager, but Kexat is the agent vault only (PD-49), and every agent-usable field is a field an attacker can try to steer. Keeping behaviour out of records means a record can be wrong but cannot act: the worst a hostile field can do is be stored, shown to the owner as untrusted text, or refused. The cost is that some imported data (for example linked custom fields or regular-expression match rules) is kept as inert owner-only text, not honoured.

Binding each secret to its place of use in the record, not in the request, is what lets the courier refuse a mismatch without trusting the agent (PD-59 rule 1) and lets the core keep the refusal indistinguishable (PD-10).

## Security and operational implications

**Rule 1: a record is data only.** No field is ever executed, evaluated, expanded as a template, or used to choose a code path beyond its declared type. A type field selects among a fixed, compiled-in set of handlers; an enumerated field (for example a match mode) selects among fixed values; every other field is bytes or text with a cap. No field refers to another record, and nothing stored in a record can read another record or start an action. Agent-written text in a record (a name, a suggested header) is shown to the owner only as untrusted text under the popup text rules (ADR 0011). Records enter through the existing intake path (agent `create_secret` and `set_value`, owner actions, import), which parses hostile input in the helper, applies the agent write limits (ADR 0028) and has no network reach; never through the courier (PD-59).

**Rule 2: each item version is sealed on its own.** As already decided (ADR 0013, ADR 0016, SA 5.2): every item version's sensitive payload is sealed with ChaCha20-Poly1305 under K_val with a fresh random 12-byte nonce and the AAD `item-payload/v1` || vault id || item id || version id. Opening one payload never opens another: each open is a separate operation that the core performs only for the version a request needs, and the AAD binds the payload to its own item and version, so a payload moved to another row fails to open. Stated limit: all payloads share K_val, so a compromised core that holds K_val can open every payload; the per-version seal separates payloads from each other and from the database pages, not from the core.

**Rule 3: a secret is bound to its place of use.** A value is released only for the place the owner recorded and approved: the exact API host for an API key (C-4, byte for byte, with the port from the record, SA 4.9.1); the SSH host plus its recorded host key and trust source for an SSH key (ADR 0022); the website host for a login or a passkey (ADR 0052). An agent may propose a place only for a record it creates (`create_secret`, or the signup tool of ADR 0052); how that place becomes usable follows the rule for records an agent created below, and the owner may confirm it at any time with Touch ID (`confirm_place`; PD-08, FR-07, FR-27, SEC 4.4). An imported place is "imported, not yet confirmed" and is unused until the owner confirms it (F2 RT-8, SA 6.2); an imported passkey becomes usable only after the owner confirms its site with Touch ID (PRD PD-79). **Records an agent created** (technical lead's ruling of 2026-12-11, recorded as PRD PD-83; maintainers may revisit, answering OQ-62 with PD-67 and PD-68): for such a record, "pending" means "not yet reviewed by the owner", not "unusable". With the PD-68 setting off, the record is Ask: its first use shows the Ask popup, and that approval also confirms its place of use, so the popup shows the place as the `confirm_place` statement does (SEC 4.8; recommended: the same fields and labels). With the setting on, the record is Free and usable on the site it was created for without owner confirmation, except that until PRD OQ-91 is decided an API key an agent created is sent by the courier only to a host the owner approved (its first Ask approval or `confirm_place`), even with the setting "accounts created by agents start as Free" on, so at Free its agent-proposed host gets the `nothing_available` reply of an unknown host until the owner confirms it (PD-59 rule (1)). Stated limit: with the setting on, an agent can create and use accounts on any site it chooses, a look-alike site included; the only secret exposed is the one it created there. This relaxes PD-08's "an agent-supplied place is unused until the owner approves it" and the earlier reading of this rule, under which such a place gave the same `nothing_available` reply as an unknown host until `confirm_place` (SA 4.4 step 5), for website accounts and other records; for an API key sent by the courier the earlier reading still holds until OQ-91 is decided. Every imported place still stays pending and unusable until the owner confirms it, with that reply meanwhile. At signup (PD-67) the extension fills the value the vault has just generated into the page the agent named; no existing secret is released by it, and the pending value may be filled again into the same recorded origin until the owner confirms or removes the record (PRD PD-77 (c)), each re-fill under the record's guard level like any use, so at Ask it shows the Ask popup (open: a bounded re-fill without a popup, PRD OQ-87). Open: whether PD-08's rule that a second secret for a place already covered stays unused until the owner approves it applies to a record an agent created (PRD OQ-86); whatever the answer, a place covered only by a Never record counts as uncovered for that rule, so the result reveals no Never record (PD-10, PD-73). Path and method scope are a roadmap item, on demand (PD-70, closing OQ-50).

**Rule 4: the injection point is part of the record and owner-only.** For an API key the header name and prefix are recorded fields, checked against the injected header allowlist and prefix rule at recording and at every injection (SEC 4.8, ADR 0020 amendment of 2026-12-07). An agent may suggest them at creation; they appear in the `confirm_place` statement as agent-written fields (SEC 4.8). Every later change is the owner action `set_injection` with Touch ID (ADR 0037). The courier puts the value only there (PD-59 rule 2).

**Rule 5: agent-readable and owner-only fields, as already decided.** An agent can learn only the name and guard level of matching Free and Ask secrets, by asking by place, plus an opaque handle (PD-10, FR-44); never a username, note or custom field, and a value only through a labelled hand-over the owner switched on (PD-11). Stated exception, by the maintainers' decision (PD-65 (c)) and not extended: a website login at Free can be obtained through the extension bridge by any program of the owner account, with no hand-over switch and no label (ADR 0052). The fill is not a hand-over, but for such a program its effect is the same, which PD-11 ("Without the switch a secret is never handed over, whatever its level") does not provide for. A Free website login or passkey is therefore an explicit, recorded exception to PD-11 (technical lead's ruling of 2026-12-11, recorded as PRD PD-80; maintainers may revisit, answering OQ-82), with the stated limit of ADR 0052: any program of the owner account can obtain a Free website login through the bridge, and an agent that controls the browser can read a filled password. A passkey's private key is never obtained this way; a signature is (ADR 0052). Never secrets are invisible. An agent can change only a value (PD-08). Everything else is owner-only. For SSH keys the ssh-agent identity list gives the public key of agent-usable keys to the SSH client (SA 4.7), as any ssh-agent does.

**Rule 6: nothing is overwritten (existing design, restated; maintainers' decision of 2026-12-11, PRD PD-86).** A new value is a new item version and the old one is kept: SA 5.1 makes the Item version table append-only, with the states current, pending generated, not confirmed and cleared, and says that pending generated passwords are always versions (F4 RT-6); PD-21 and FR-30 keep every earlier version until the owner clears it with Touch ID; `restore_version` appends a copy rather than reviving a row (SA 6.20, ADR 0037). A change made by an agent stays pending until the owner confirms: PD-08, FR-28 and SA flow 6.6 hold an agent-typed value in its own Touch ID request, and PD-67 saves a signup password as a pending version that becomes current only when the owner confirms, the agent's own report not being evidence. For a record an agent created, pending means not yet reviewed, not unusable (rule 3). Stated mismatch, not settled by the rulings of 2026-12-11: PD-08 and FR-28 let a vault-generated value that replaces the value of an existing Free record become current with no popup (SA 4.5), which does not match PD-86 (every agent change stays pending until the owner confirms); how FR-28 and PD-08 conform to PD-86 is open as PRD OQ-84.

**Vault setting: starting level of records an agent created (PD-68).** A record an agent created, through `create_secret` or a signup (PD-67), starts at Ask (PD-09, FR-05). The vault has one owner setting, "accounts created by agents start as Free", off by default; when it is on, everything an agent creates starts at Free: website accounts from signup, and API keys or other records an agent adds (maintainers' decision of 2026-12-11, PRD PD-72 answering OQ-79; the reason given: the agent created it or already saw it). Interim exceptions while PRD OQ-91 and OQ-93 are open: an API key's agent-proposed host is used only after the owner approves it, and a passkey created through the bridge starts at Ask. There is no other switch: no per-agent, per-session or per-type variant, and a global "skip all approvals" switch is rejected for good (PD-68, FR-06). The setting changes only the starting level and, through it, how a record an agent created is first used (rule 3): an agent still never chooses a level (PD-09), the agent write limits (ADR 0028) and the label rules (PD-09, FR-49) are unchanged, and Never stays invisible. Turning it on gives agents more, so under PD-06 it is an owner action with Touch ID, owner socket only, logged; turning it off needs none. Recommendations, not decided: (a) when the owner turns it on, Kexat shows the plain warning that ADR 0052 requires on Free for website logins and passkeys, together with the stated limit of rule 3 for agent-created records at Free (an agent can create and use accounts on any site it chooses, a look-alike site included), as fixed texts of the owner window; (b) the setting is stored with the vault's other policy rows where agents cannot edit them (PD-06).

**Owner view of records an agent created** (maintainers' decision of 2026-12-11, PRD PD-73 answering OQ-76): records created by agents are shown to the owner in their own list, apart from the owner's own records; unconfirmed ones never mix in. This is a rule of the owner window only and changes no field an agent can read.

**Fields per type for the first release.** "Sealed" means inside the version payload of rule 2; "record" means a row field in the SQLCipher database. Fields marked *proposed* were new relative to SA 5.1 and stay proposed with this ADR; the rest restate SA 5.1, SA 4.5, SEC 4.8 and the PRD.

| Type | Field | Where | Who can read or change it |
|---|---|---|---|
| Every item | item id, type, status (active, pending owner confirmation, deleted), created by, current version id, owner-only flag (RSA and, until OQ-61, ECDSA SSH keys) | record | Owner reads; the core sets |
| Every item | name | record | Agent reads (PD-10); owner changes |
| Every item | guard level, hand-over switch | record | Agent reads the level only through `find_secrets` (PD-10); owner changes (PD-08, PD-11) |
| Every item | notes (*proposed* as an item field; today implied by import "with every field intact", FR-45) | sealed | Owner only |
| Every item | custom fields: name, typed value (text, hidden, boolean), each inert data (*proposed* placement) | sealed | Owner only (FR-45) |
| Every item | expiry date: optional, owner-only, shows a reminder to the owner and never acts (*proposed*; kept by the ruling of 2026-12-11 on OQ-70) | record | Owner only |
| Every version | version id, number, created at, origin, state, creating session, agent-exposed flag and its log entry | record | Owner reads (SA 5.1) |
| API key | value | sealed | Agent may set a new value (PD-08); not returned to agents except by a labelled hand-over (PD-11) |
| API key | place: exact host and port (C-4), the host stored as lowercase ASCII or punycode, exact (IMPLEMENTATION_PLAN record schema), with no trailing dot (*proposed*); the owner-only flag "recorded as private" that lets the private-address check pass for this host (SA 4.9.3 step 1; *proposed* as a record field) | place of use | Owner only; agent may propose the host (rule 3); only the owner sets the private flag |
| API key | injection header name and prefix | record (SA 5.1) | Owner only; agent may suggest at creation (rule 4) |
| SSH key | private key | sealed | Not returned to agents except by a labelled hand-over (PD-11) |
| SSH key | key algorithm (*proposed*), public key and its SHA-256 fingerprint (*proposed*, derived from the private key at creation or import and checked against it) | record | Owner reads; the SSH client receives the public key through the identity list (SA 4.7) |
| SSH key | places: SSH host plus recorded host key and trust source | place of use | Owner only (ADR 0022, `record_host_key`) |
| Website login | password; authenticator seed (`totp_uri` parsed in the helper as data) | sealed | Password: not returned to agents except by a labelled hand-over (PD-11); whether a hand-over includes the seed is open (OQ-58) |
| Website login | username (*proposed*: sealed, since PD-10 keeps usernames from agents); required for a record created at signup (PD-67); compared after trimming and case-folding for the signup duplicate check (PRD PD-77 (b)) | sealed | Owner only; the agent supplies it at signup and cannot read it back |
| Website login | place: website host or host list, in the same canonical form as an API key's host, `https` only, with port 443 unless the owner records another (*proposed*); fill match mode: exact host only until maintainers decide the base-domain opt-in of PD-34 (d), which the rulings of 2026-12-11 did not settle | place of use | Owner only; agent may propose (rule 3) |
| Passkey | private key (*proposed*), with credential id, relying party id, user handle and algorithm (*proposed*, named as in the WebAuthn specification; the field set is UNVERIFIED against it until the passkey work); the signing algorithm is open and needs its own ADR against ADR 0045 before any passkey signing is built (ADR 0052) | sealed (key); record (the rest) | Key: never returned to agents and never handed over; the vault signs (PD-66). Owner chooses the level (PD-65 (c)). An agent may create a passkey with one Touch ID at creation; an imported passkey item (PD-45 (c)) becomes usable only after the owner confirms its site with Touch ID (PRD PD-74, PD-79) |
| Passkey | place: the relying party id as claimed by the extension, which the vault cannot verify (PD-66) | place of use | Owner only; agent may propose (rule 3) |
| Card, note, identity | every imported field, intact | sealed | Owner only, at Never (PD-12, FR-45) |

**What established password managers store (research, 2026-12-11).** Bitwarden has five item types: Login, Card, Identity, Secure note and SSH key, and no API-key type (VERIFIED, https://bitwarden.com/help/managing-items/). Its export item carries `passwordHistory`, `type`, `reprompt`, `name`, `notes`, `favorite`, `fields`, a folder id and, for a login, `uris` (each with `match` and `uri`), `username`, `password` and `totp` (VERIFIED, https://bitwarden.com/help/condition-bitwarden-import/). Its custom fields are Text, Hidden, Checkbox (Boolean) and Linked, where Linked ties the field's value to the item's username or password (VERIFIED, https://bitwarden.com/help/custom-fields/). Its URI match modes are Base domain (default), Host, Starts with, Regular expression, Exact and Never (VERIFIED, https://bitwarden.com/help/uri-match-detection/). Its SSH key item holds a key name, a private key, a public key and a fingerprint; the key material cannot be changed after creation, and "There is no mechanism to specify which key should be used for a given host" (VERIFIED, https://bitwarden.com/help/about-ssh/). 1Password's API Credential category has built-in fields "key name, credential, and hostname", and its Login has "username, password, website, and one-time password" (VERIFIED, https://support.1password.com/item-categories/). Its field types include concealed, OTP, URL, date and month-year (VERIFIED, https://www.1password.dev/cli/item-fields/). Its "Only fill on this exact host" option matches the host including the port, treats `www` as a distinct host and matches no subdomain (VERIFIED, https://support.1password.com/autofill-behavior/). Its SSH agent configuration chooses which keys are offered, while matching keys to hosts is left to the SSH client configuration (VERIFIED, https://www.1password.dev/ssh/agent/config/). All fetched 2026-12-11.

**Candidate fields (ruled by the technical lead on 2026-12-11, PRD PD-81 answering OQ-70; maintainers may revisit).** The ruling keeps the port and an optional reminder-only expiry date and rejects several hosts, regular-expression matching, linked fields and attachments; the other rows keep their outcome as written.

| Candidate | Seen in | Outcome |
|---|---|---|
| Port as part of an API key's place | 1Password exact host includes the port | Kept (ruling of 2026-12-11): SA 4.9.1 already takes host and port from the record; stated in the place field |
| Several hosts per API key | Bitwarden several URIs per item | Rejected (ruling of 2026-12-11): one exact host per place (C-4); a second host is a second place the owner approves |
| Match modes beyond exact host (prefix, regular expression) | Bitwarden Starts with, Regular expression | Rejected (rule 1; ruling of 2026-12-11); for logins, the base-domain opt-in (PD-34 (d)) is not settled by the rulings of 2026-12-11, so exact host only until maintainers decide |
| Path and method scope | none of the above | Roadmap, on demand (PD-70, closing OQ-50); not in the first release |
| Expiry or review date for a key | 1Password date field type | Kept (ruling of 2026-12-11): optional owner-only date that only shows a reminder to the owner; it never acts (rule 1) |
| Password history | Bitwarden `passwordHistory` | Not needed: versions are kept until the owner clears them (PD-21, SA 5.1) |
| Re-prompt flag | Bitwarden `reprompt` | Not needed: the guard level (Ask, Never) is the per-secret prompt |
| Folders, favourites, tags | Bitwarden folder and favourite | Later, owner-only and never agent-readable; not in the first release |
| Linked custom field | Bitwarden Linked | Rejected as a field (ruling of 2026-12-11): imported as inert owner-only text, never resolved (rule 1) |
| Attachments and files | Bitwarden attachments, 1Password file field | Rejected (ruling of 2026-12-11): new parse surface and size; reconsider with its own ADR |
| SSH key algorithm, public key, fingerprint | Bitwarden and 1Password SSH key items | Keep as proposed in the table above |
| Encoding of the injected value (raw after the prefix, or HTTP Basic) | Stripe accepts HTTP Basic or Bearer (VERIFIED, https://docs.stripe.com/api/authentication, 2026-12-11) | Pending: an enumerated field is allowed by rule 1, but whether F2/S-6's Basic case needs it is for the egress work |

## Evidence

- Maintainers' direction of 2026-12-11, recorded as PRD PD-62.
- [SYSTEM_ARCHITECTURE 4.4, 4.5, 4.7, 4.9.1, 5.1, 5.2, 6.2](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 4.4, 4.8](../security/SECURITY_ARCHITECTURE.md); [ADR 0013](0013-storage-sqlcipher-value-seal.md), [ADR 0016](0016-key-hierarchy.md), [ADR 0020](0020-blind-http-egress.md), [ADR 0022](0022-ssh-agent.md), [ADR 0028](0028-agent-write-limits.md), [ADR 0037](0037-owner-actions-touch-id-binding.md), [ADR 0050](0050-vault-and-courier-split.md).
- Bitwarden item types: https://bitwarden.com/help/managing-items/ ; export fields: https://bitwarden.com/help/condition-bitwarden-import/ ; custom fields: https://bitwarden.com/help/custom-fields/ ; URI match detection: https://bitwarden.com/help/uri-match-detection/ ; SSH keys: https://bitwarden.com/help/about-ssh/ . All VERIFIED 2026-12-11.
- 1Password item categories: https://support.1password.com/item-categories/ ; field types: https://www.1password.dev/cli/item-fields/ ; exact host: https://support.1password.com/autofill-behavior/ ; SSH agent configuration: https://www.1password.dev/ssh/agent/config/ . All VERIFIED 2026-12-11.
- Stripe HTTP Basic or Bearer: https://docs.stripe.com/api/authentication, VERIFIED 2026-12-11.
- Bitwarden has no API-key item type: VERIFIED 2026-12-11 (managing-items page). OQ-58, which marked this UNVERIFIED, is otherwise unchanged.

## Decision

This ADR is the one home of the vault record structure. A record is data only (rule 1); each item version is sealed on its own as ADR 0013 and ADR 0016 decide (rule 2); a secret is released only for the place the owner recorded and approved, or, for a record an agent created, as rule 3 states for such records (rule 3); the injection point is part of the record and owner-only (rule 4); agent-readable and owner-only fields stay as decided (rule 5); nothing is overwritten (rule 6, existing design). The first-release fields per type are the table above, the fields marked proposed included; the candidate fields have the outcomes of the ruling of 2026-12-11 (OQ-70). The vault holds one owner setting for the starting level of records an agent created (PD-68), off by default, turned on with Touch ID; when on, everything an agent creates starts at Free (OQ-79), except a passkey created through the bridge, which starts at Ask until OQ-93 is decided. A record an agent created is pending in the sense of not yet reviewed, not unusable: at Ask its first approval also confirms its place, at Free it is usable on the site it was created for, with the stated limit of rule 3 (OQ-62), except an API key sent by the courier, whose agent-proposed host is used only after the owner approves it until OQ-91 is decided. A Free website login or passkey is an explicit, recorded exception to PD-11 (OQ-82). Passkey records follow PD-66 with the fields above; an agent may create one with one Touch ID, and an imported one is usable only after the owner confirms its site with Touch ID (OQ-80). Later, on demand (PD-70): path and method scope for the API key place. Open, not decided here: the import mapping and the authenticator seed on hand-over (OQ-58), how owner-only items fit the guard levels (OQ-61), the vault-generated value on an existing Free record (rule 6), the encoding of the injected value, and the passkey signing algorithm, which needs its own ADR against ADR 0045 (ADR 0052).

## Consequences and accepted compromises

- SA 5.1 is read through this ADR for the Item, Item version and Place of use rows, and SA 4.5 (`create_secret`) and SA 6.2 step 10 (import) are rewritten to point here.
- Imported behaviour that rule 1 forbids (regular-expression and prefix match rules, linked custom fields) is kept as inert owner-only text and not honoured; the import summary tells the owner so.
- Adding a type or an agent-usable field needs an amendment to this ADR.
- PRD requirements that change with this ADR, through PRD section 21: FR-05 and FR-27 (the PD-68 setting and its scope), FR-06 (to name the one setting it allows), FR-01 and FR-21 (passkeys, PD-66), FR-45 (notes and custom fields placed in the sealed payload), FR-22 (the port as part of the recorded site), FR-07 and PD-08 as read for records an agent created (rule 3), PD-11 with its explicit exception for Free website logins and passkeys (rule 5), and the import mapping of OQ-58.
- SEC 11: no row is narrowed or added for this ADR. "Records are data only" is a design rule, not a public claim, and is not stated as one unless SEC 11 carries it.
- No new cryptography, no new key and no new HKDF label: rule 2 restates ADR 0013 and ADR 0016.

## Revisit conditions

- The passkey work fixes the signing algorithm and the WebAuthn fields: amend the passkey rows here.
- Path or method scope is requested (PD-70): add the field to the API key place by amendment.
- A request-signing scheme beyond SSH and passkeys is added (PD-70): add its type here.
- Maintainers widen or narrow the PD-68 setting: amend the vault setting here; a second switch is not allowed (PD-68).
- A field is found that an agent can use to steer a code path, read another record or start an action: remove or re-type it, as rule 1 requires.

## Amendment (2026-12-12): acceptance and the starting-level setting without exceptions

The maintainers accepted this ADR on 2026-12-12 (PRD PD-93), still pending SA/S-11 for the website login and passkey rows. The fields marked *proposed* above are accepted with it. Where this amendment and the text above differ, this amendment wins.

- **The setting covers everything an agent creates, with no interim exception (maintainers, PRD PD-87 to PD-89).** With the owner's setting "accounts created by agents start as Free" on, an API key or other record an agent created is usable at once at the host the agent recorded, with no owner approval (PD-88), and a passkey an agent creates needs no Touch ID and starts at Free (PD-89). The "interim exceptions while PRD OQ-91 and OQ-93 are open" in the vault-setting paragraph, in rule 3 and in the Decision above no longer hold. With the setting off (the default), such a record starts at Ask, and its first approval also confirms its place.
- **Rule 3 for an API key an agent created.** Its place is the host the agent recorded when it created the record, frozen at creation; any later change of it is an owner action (ADR 0037). The courier sends to that host as a labelled exception to its rule (1) (ADR 0050 amendment of 2026-12-12). Stated limit: the agent already holds that key, so this protects nothing from that agent, and the courier sends the key to the host the agent chose. Every imported place still stays pending and unusable until the owner confirms it.
- **The fence stays the owner's (PD-87).** Records the owner made keep their guard level and place; Never stays invisible (PD-10); an agent can never turn on the setting, which stays an owner action with Touch ID (ADR 0037; a window-driving agent can stage it for the owner's touch, THREAT_MODEL T-011), and never lowers a guard level; there is no global "skip all approvals" switch.
- **Stated limits for passkeys (PD-89).** A Free passkey an agent created is usable by every agent and every program of the owner account through the bridge, not only by its creator. "An agent created the record" is not "the agent owns the account": an agent that drives a browser in which the owner is logged in can add a passkey to the owner's real account, and the vault cannot tell; the real guard is which browser profile the owner hands to an agent. With the setting on, a passkey the owner registers through the page also starts at Free, because every creation through the bridge is classed as an agent's (ADR 0052 (m)); this is open as PRD OQ-95.

## Amendment (2026-12-13): owner passkey registrations through the bridge

The maintainers decided on 2026-12-13 (PRD PD-94, answering OQ-95). Where this amendment and the text above differ, this amendment wins.

- **Owner registrations (PRD PD-94).** Every creation through the bridge stays classed as created by an agent, since the vault cannot tell an owner registration from an agent's (ADR 0052 (m), PRD PD-89). With the setting "accounts created by agents start as Free" on, a passkey the owner registers through the browser bridge therefore also starts at Free with no Touch ID. This is accepted as a stated limit. It replaces the words "this is open as PRD OQ-95" in the amendment of 2026-12-12.
- **Owner control.** The owner can raise the level of any record at any time (PD-08).
- **Warning.** When the owner turns the setting on, the owner window shows, among the fixed texts of recommendation (a) of the starting-level setting, a fixed text saying that a passkey the owner registers through the browser also starts at Free with no Touch ID, and the documentation states the same. The rest of recommendation (a) stays a recommendation.
- **Guards unchanged.** Only the owner turns the setting on, with Touch ID on the owner socket; records the owner made outside the bridge keep their level (PRD PD-87).

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 items 9 and 10 (PRD OQ-121, OQ-122) propose that in 0.1 a record's host is fixed when the record is saved and never changes, with no change command and no copy to a new host, and that each secret carries a blind or visible mark fixed at save. Item 3 (OQ-117) proposes that every record is Free, so the starting-level setting and the owner review of agent records do not apply in 0.1. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-117, OQ-121 and OQ-122 are ruled.

ADR 0059 item 24 (PRD OQ-118, OQ-119) proposes these 0.1 record rules. Delete sets status `deleted` and keeps every version payload, which amends the SA 5.1 tombstone rule for 0.1; restore is in place, with the same item id, host and mark, appended as a new version. `set_value{ref, value, expected_version}` is refused with a fixed `version_conflict` code on mismatch, and delete and restore likewise. A generated signup password version is current at once and committed with full fsync before the value is returned (the pending state of PD-67 has no exit in 0.1). Refs resolve to an immutable record id that is never reused after delete; a host-only match is refused when more than one record covers the host. `kexat list` and each session's first reply show "value changed <time> by <label>". Stated limit: an agent can replace a secret's value with its own; the host stays fixed, the account behind the key does not (T-055). Item 26 (OQ-126, OQ-127) proposes that import never writes into a record it did not create: dedupe uses an import fingerprint (the export item id when present, else type plus exact host plus username) stored only on import-created records; the same fingerprint with the same value is skipped, with a new value is a new version, and a collision with a non-import record or two rows with one fingerprint is shown as a conflict, unchecked. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-118, OQ-119, OQ-126 and OQ-127 are ruled.

Note (2026-12-27): in 0.1 a row with a known fingerprint and a new value replaces the stored value only when the owner ticks it, and a stored authenticator seed stays when the file has none (PRD PD-163). Proposed: other parts missing from the file stay as well (ADR 0059, amendment of 2026-12-27 on what an import replaces). What else an agent may learn from the comparison and from the look-up of a host is listed in point 4 of that amendment (Proposed, PRD OQ-143).

## Amendment (2026-12-22): the type `environment_value` (Proposed)

Proposed, pending PRD OQ-174; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0059 on the record kind and the blind mark.

- **New type.** The closed set of types gains `environment_value`: a value that a program must read itself, such as a token in an environment variable. In the policy digest of the ADR 0016 amendment of 2026-12-22 (Decision 4) its item type has the value 8 and its place kind the value 3, look-up only. This amendment adds both values to the tables there, and they need the review of ADR 0042.
- **Fields.** Its fields are a name, a place and the value. The type has no injection header or prefix, no username and no authenticator seed.
- **Value.** The value is sealed like every other secret (rule 2) and is visible to agent.
- **Place.** The place serves only to find the record and is never a courier destination.
- **After 0.1.** The type stays in the set after 0.1. How the guard level and the hand-over switch apply to it in 0.2 is decided with the 0.2 plan.

## Amendment (2026-12-22): what an import match shows (Proposed)

Proposed, pending PRD OQ-143; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0059 on import. It applies to 0.1 only.

- **Rule 5, an added exception.** The core cannot tell an import the owner started from one an agent sends. An agent that sends an import row with the fingerprint of a record made by an earlier import may therefore learn that this record exists, its host, whether it holds the value sent (for a login, only when the host sent is the same) and, for an API-key row, the record's header and prefix.
- **Conflicts.** A row that collides with a record no import made is shown as a conflict, so the agent may learn that a record for that host and username exists.
- **Unchanged.** The reply carries no value and no username the agent did not send, and a deleted record is never shown.

## Amendment (2026-12-22): the kind as an agent-readable field (Proposed)

Proposed, pending PRD OQ-157; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0059 on a record's kind. It applies to 0.1 only.

- **Rule 5.** An agent may also learn the type of a record that is not deleted, by asking by its place or by its `ref`.
- **By `ref`.** An agent that asks by `ref` also gets the place of that record.
- **Unchanged.** Notes and custom fields stay unreadable to agents, and there is no list.

## Amendment (2026-12-22): what an agent may learn of a deleted record (Proposed)

Proposed, pending PRD OQ-159; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0059 on a delete whose reply was lost. It applies to 0.1 only.

- **Rule 5, an added exception.** An agent that names a deleted record by its `ref` in a delete or a restore may learn that the record exists and is deleted, and its version number. The reply to a delete that is repeated with the right version number states both; `version_conflict` shows that the record exists, a look-up that does not find it then shows that it is deleted, and the number can be found by trying.
- **Unchanged.** No reply about a deleted record carries its name, place, type, username or value. A look-up never shows a deleted record, by place or by `ref`.

## Amendment (2026-12-22): the username of a website login in 0.1 (Proposed)

Proposed, pending PRD OQ-160; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0059 on the username of a login. It applies to 0.1 only.

- **Rule 5, an added exception.** The `reveal` reply that returns a website login's password to an agent also returns its username. No other reply, message or log entry carries it.
- **Storage.** The username stays sealed in the version payload.
- **`kexat list`.** Where the amendment of 2026-12-21 names `kexat list`, it is a root step of the owner and not an agent command.
- **After 0.1.** The username row of the field table stands as written for 0.2.

## Amendment (2026-12-22): the version number, and the name in each version (Proposed)

Proposed, pending PRD OQ-161; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0059 on the version check for `edit_item`. It applies to 0.1 only.

- **Rule 5.** An agent may also learn the current version number of a record that is not deleted, in a look-up and in the reply to its own save or change.
- **Rule 6.** A change of the name or the username appends a new item version, as a change of the value does.
- **Name.** Each version payload also holds the name the record had in that version. The record row holds the current name.

## Amendment (2026-12-22): the name joins the open payload serialization (Proposed)

Proposed, pending PRD OQ-161; it takes effect only when maintainers accept it, together with the amendment of this date on the version number and the name in each version. It applies to 0.1 only and decides no byte layout.

- **What is open.** No record says how several fields of one version payload are joined into bytes. The ADR 0013 amendment of 2026-12-22 on the byte layout of the value seal (item 5) and the ADR 0045 amendment of 2026-12-22 on the seed record (item 4) leave this to an amendment of this ADR.
- **What the name changes.** With the name in each version, the payload of every type has more than one field, an API key included. The serialization must therefore cover every type, and the name is one of its fields.
- **Order of work.** That amendment gives the serialization a version of its own, gets the review of ADR 0042 and is accepted before the first payload is stored, the canary item of setup included. Until then no code stores a version payload.

## Amendment (2026-12-23): serialization of the version payload in 0.1 (Proposed)

Proposed, pending PRD OQ-161, and for the fields they concern also OQ-160 (the username), OQ-174 (`environment_value`) and OQ-143 (what an import stores); it needs the review of ADR 0042 and takes effect only when maintainers accept it, together with the two amendments of 2026-12-22 on the name in each version and on the open payload serialization. It applies to 0.1 only. It writes entry 2 of "Work owed before build" of ADR 0016 (amendment of 2026-12-22 on the policy digest with the root settings), except the canary item of setup, which stays owed there. It adds no label, no key and no construction, and it does not touch the nonce rule (PRD OQ-109).

**What it is.** The version payload is the plaintext of the value seal (ADR 0013, amendment of 2026-12-22 on its byte layout, item 5). An AEAD plaintext is not a covered input (ADR 0016 amendment of 2026-12-13, rule 1), so it carries no label. Its fields use the byte forms of rules 5 to 11 of that amendment ("rule n" below), so that one encoder writes both (proposed choice). The seal authenticates the whole payload under the associated data of ADR 0013, which binds it to its vault, item and version.

**Payload, version 1.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Payload version, value 1 | u8 format version (rule 6) | 1 byte |
| 2 | Item type | u8 (rule 6), the values of ADR 0016 (Decision 4 of its byte-layout amendment, and Part 2 of its amendment pending PRD OQ-174): 1 `api_key`, 3 `login`, 8 `environment_value` | 1 byte |
| 3 | Name | Text (rules 7 and 11) | u32 length, then 0 to 65,536 bytes |
| 4 onward | The fields of the type, below | | |

**Fields of each type.**

| Type | # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|---|
| 1 `api_key` | 4 | Value | Byte string, length-prefixed (rules 7 and 8) | u32 length, then 1 to 65,536 bytes |
| 3 `login` | 4 | Password | Optional (rule 9): when present, byte string, length-prefixed (rules 7 and 8) | 1 byte; then a u32 length and 1 to 65,536 bytes when present |
| 3 `login` | 5 | Username | Optional (rule 9): when present, text (rules 7 and 11) | 1 byte; then a u32 length and 0 to 65,536 bytes when present |
| 3 `login` | 6 | Authenticator seed | Optional (rule 9): when present, the seed record of ADR 0045 (amendment of 2026-12-22 on the TOTP seed record), length-prefixed (rules 7 and 8) | 1 byte; then a u32 length and 25 to 79 bytes when present |
| 8 `environment_value` | 4 | Value | Byte string, length-prefixed (rules 7 and 8) | u32 length, then 1 to 65,536 bytes |

- **Fields (from the records).** The name is in every version (amendment of 2026-12-22 on the name in each version). The value of an `api_key` and the password, username and seed of a `login` are the fields this ADR's fields table marks "sealed" for those types. The value of an `environment_value` is sealed by the amendment of 2026-12-22 on that type ("The value is sealed like every other secret"), which the rows below restate; ADR 0059 (amendment of 2026-12-22 on the mark, pending PRD OQ-174) gives 0.1 these three kinds only. The seed is accepted for a `login` only (ADR 0059, amendment pending PRD OQ-158). The fields table also marks notes and custom fields "sealed" for every item. Version 1 has no field for them (proposed choice): an import in 0.1 leaves them out (ADR 0059, amendment pending PRD OQ-143), and `edit_item` changes only the name and a login's username under the ADR 0059 amendment pending PRD OQ-161. The records differ on `edit_item`: SA 6.20, which ADR 0059 item 19 makes an agent command, also gives it notes and custom fields (SA 4.5.1). Leaving them out therefore rests on the recommendation of PRD OQ-161, which names this choice and its alternative. This narrows item 5 of the ADR 0013 byte-layout amendment, under which the plaintext holds every field marked "sealed", for 0.1 only, and maintainers decide it under PRD OQ-161, with this amendment. If a ruling gives them to 0.1, they take a new payload version.
- **The item type in the payload (proposed choice).** The type is a record field, and the associated data of the seal does not hold it. With the type inside the payload, a changed type field of the row makes the reader refuse the payload rather than read it under another type's fields. The reader compares it with the type of the row before it reads field 3.
- **A login with no password (proposed choice).** Field 4 is the presence byte 0x00. A password that is present has at least 1 byte, so an empty password cannot be encoded and "none" has one form. The password is optional because a payload must hold every login that the import checks accept, and an import row can carry a login with no password (ADR 0059, amendment of 2026-12-23 on the import set hash, Proposed). Each field that a login has in both layouts is required or optional in both. A use that needs the password of a login that has none refuses with a typed error; it never returns an empty password.
- **A login with no seed.** Field 6 is the presence byte 0x00, as ADR 0045 (amendment of 2026-12-22 on the seed record, item 4) asks. An empty byte string never stands for it.
- **A login with no username.** Field 5 is the presence byte 0x00. Whether a login may be saved without a username, or with an empty one, is a rule of saving and is not set here; both forms are distinct in the bytes (rules 7 and 9).
- **Caps (proposed choice).** 65,536 bytes for each field other than the seed: the limit for each value of ADR 0028 (L-1) and the field cap of the import parser (ADR 0059, import limits). For a name and a username, the ADR 0059 amendment of 2026-12-23 on the import set hash (Proposed) gives 1 to 65,536 bytes in an import row. The upper cap is the same here. The lower bound here is 0, so every name and username that an import row can carry fits this payload, and the two caps do not conflict; an import row still refuses an empty name. Whether a name may be empty in a record saved another way, and the shortest API key of 8 bytes (ADR 0020), are rules of saving; the payload checks only the caps above. The largest payload is 196,708 bytes (a `login` with every field at its cap), under the 1 MiB cap of the seal (ADR 0013).

  Note (2026-12-27, Proposed), one form for an empty text: a save, an edit or an import that creates a record, with an empty username, stores the username as absent (presence byte 0x00), and an empty name is refused with `invalid_request`. An export cannot always tell an empty field from a missing one, and without this rule two builds would seal different bytes for the same record. A ticked change of an import with an empty username keeps the stored one (ADR 0059, amendment of 2026-12-27 on what an import replaces, point 2). The payload decoder does not change: it accepts both forms. Tests: a save, an edit and an import that creates a record, each with an empty username (presence byte 0x00) and with an empty name (refused; for an import row the host takes its place, ADR 0059).

- **Version.** The payload version joins the format versions of IMPLEMENTATION_PLAN 6.2. A field added later, for 0.2 or for notes, takes a new payload version; no field of version 1 is reserved for it.

**Rows of the fields table for `environment_value` (restated).** The fields table has no row for the type. These rows restate the amendment of 2026-12-22 on the type, pending PRD OQ-174, and for the place the amendment on the kind, and add nothing to them.

| Type | Field | Where | Who can read or change it |
|---|---|---|---|
| Environment value | value | sealed | Visible to agent (amendment on the type, "Value") |
| Environment value | place: look-up only, never a courier destination (place kind 3, ADR 0016) | place of use | The amendment on the type sets no rule for who reads or changes it. An agent that asks by `ref` gets it (amendment of 2026-12-22 on the kind, pending PRD OQ-157) |

The name is in the rows for every item, and the type has no injection header or prefix, no username and no authenticator seed (amendment on the type, "Fields").

**Decoding: reject, do not repair.** The core decodes the payload only after the seal has verified, and holds it in the secret buffer type (AGENTS.md section 7.2). A payload holds every field of its type in full. Before each read the decoder checks that the bytes left are enough: for the version byte, the item type, each presence byte, each length prefix and the bytes that a prefix announces. A missing presence byte is never read as "absent". It refuses, with a typed error that carries no byte of the payload: a payload that ends before the last field of its type is complete, an empty payload included; a payload version other than 1; an item type other than 1, 3 or 8, or one that differs from the row's; a length over its cap or past the end of the payload, checked before the bytes are read; a value of 0 bytes, or a password that is present with 0 bytes; a presence byte other than 0x00 or 0x01; text that is not valid UTF-8; a seed record that the decoder of ADR 0045 refuses; and any byte after the last field of the type. It applies no default and tries no other version. *Note (2026-12-30, Proposed): the decoder goes field by field in the order of the payload, and the first fault gives the error. The bytes after the last field are checked last. A length outside the bounds that the table gives for its field, 0 bytes included, is one error, and so is an item type that is not allowed or differs from the row's. These bounds are checked before the bytes left in the payload are. The length bounds of the seed record come before its own decoder. Vectors with two faults each: a value over its cap and a byte after the last field give the length error; a length over its cap that also runs past the end of the payload gives the length error, not the error for a payload that is too short; a bad presence byte and a later field that is not UTF-8 give the presence error; a name that is not UTF-8 and a later length past the end of the payload give the UTF-8 error.* The encoder makes the same checks on each field before the seal, and on a failure it refuses with a typed error and seals nothing, so it never writes a payload that the decoder refuses.

**Where the decoder runs.** In the core, by the CTO session's ruling on 2026-12-24. AGENTS.md section 7.3 asks for a ruling before a parser is added to the core; this amendment stays Proposed. The reasons:

- The value seal authenticates the whole payload under K_val before the decoder reads its first byte, and only the core's own encoder writes the framing (the version, the item type, the presence bytes and the length prefixes).
- A decoder in the parser helper would send secrets across a process boundary, and 0.1 has no parser helper (ADR 0059 item 12).
- The decoder of the seed record already runs in the core, after the seal has verified (ADR 0045, amendment of 2026-12-22 on the TOTP seed record).

The contents of the fields stay agent-supplied: a name, a username or a value can hold any bytes that its field allows. The seal proves who wrote the payload, not that its contents are harmless. The decoder therefore meets every rule of AGENTS.md section 7.3: caps checked before a read, typed errors, no panic, a corpus and the 24-hour fuzz gate.

**Options considered.**

- A self-describing form with a tag before each field: rejected, because it allows fields in any order and repeated or unknown tags that the decoder must then refuse, and 0.1 has a fixed field set for each type.
- One layout for every type, with every field optional: rejected, because it allows payloads that no type has, such as an `api_key` with a username.
- A required password for a `login`: rejected, because a login with no password that the import checks accept would have no payload.
- A label at the start: rejected, because the payload is not a covered input and a label would be a new registry entry with no use the seal does not already give.

**Evidence.**

- The field set of each 0.1 type: this ADR, its fields table and its amendments of 2026-12-22; ADR 0059, amendments of 2026-12-22 on the mark, on import and on an authenticator seed for a login that exists, and amendment of 2026-12-23 on the import set hash (which fields of a login are optional); ADR 0045, amendment of 2026-12-22 on the TOTP seed record. VERIFIED by reading the records, 2026-12-23.
- The caps of 65,536 bytes: ADR 0028 (L-1) and ADR 0059, amendment of 2026-12-22 on import limits (64 KiB per field). VERIFIED by reading the records, 2026-12-23.

**Consequences.**

- **Vectors needed, not written here.** They wait for M1 (spike F5/SP-10) and are checked against a second implementation (ADR 0042), with throwaway values. One payload of each type; a `login` with and without a password, with and without a username and with and without a seed, and one with all three absent; an empty username against an absent one; an empty name; each field at its cap. Refusals: payload version 0 and 2; item type 0, 2 and 9, and a type that differs from the row's; a value of 0 bytes for `api_key` and for `environment_value`; a password that is present with 0 bytes; a username that is not valid UTF-8; each cap plus one; a length one byte short and one byte long; a presence byte 0x02 for each optional field; a name that is not valid UTF-8; a seed record of 24 bytes; a byte after the last field; an empty payload; and a payload of each type cut short, so that at least its last byte is missing: at every field boundary, after every presence byte (0x01 included), after 0, 1, 2 and 3 bytes of every length prefix, and inside the content of every length-prefixed field whose content is 2 bytes or more. Refusals by the encoder, each with a typed error and nothing sealed: item type 0, 2 and 9, and a type that differs from the row's; a value of 0 bytes for `api_key` and for `environment_value`; a password that is present with 0 bytes; a name that is not valid UTF-8; a username that is not valid UTF-8; a seed record that the decoder of ADR 0045 refuses, the one of 24 bytes included; and each cap plus one. The encoder cannot be made to write the other forms that the decoder refuses, so they have no encoder vector: it writes the payload version as the constant 1, each presence byte as 0x00 or 0x01, each length prefix from the bytes that follow it, and exactly the fields of the type, in order, with nothing after the last. The decoder is a parser under AGENTS.md section 7.3: it has a corpus that holds these cases and joins the 24-hour fuzz gate.
- **Dependents at acceptance.** ADR 0013 (item 5 of its byte-layout amendment points here) and ADR 0045 (item 4 of its seed-record amendment); IMPLEMENTATION_PLAN 6.2 (the payload version) and the F5/SP-10 row of IMPLEMENTATION_PLAN section 2; the SA/S-26 and F2/S-1 rows there (a fuzz harness for the payload decoder); SEC 5.7, TESTING_STRATEGY DF-08 and RG-07 and the F5/SP-11 row of IMPLEMENTATION_PLAN section 2 (the lists of compositions that need a second implementation or a review); and entry 2 of "Work owed before build" of ADR 0016, which this amendment closes when it is accepted for the serialization only: the part on the canary item stays open.
- **What stays open.** The canary item of setup, the first payload a vault stores. Its item type and its plaintext, which ADR 0013 (item 5) also leaves to an amendment of this ADR, are not set here. Both are still owed under entry 2, with their test vectors and the review of ADR 0042, before setup stores the canary item. The decoder above accepts only item types 1, 3 and 8, so a canary of another type also needs a change of this layout.
  - *Note (2026-12-24).* The amendment of 2026-12-24 below on the canary item (Proposed) sets both and makes that change.
- **Refusal for a login with no password, owed.** The error code of that refusal (SA 4.12), and what PD-10 requires of it, so that the refusal tells an agent no more than it may know. Both are set before the first use that needs a password is built.
- No guard is loosened, and no security claim is added (SEC 11 unchanged).

## Amendment (2026-12-24, PD-135): a login with no password

Accepted by the maintainers (PRD PD-135); it takes effect with the merge of the pull request that adds it. Everything above stays as written and is read with this amendment.

- **The refusal.** An agent may be told that a login has no password. A call that needs the password of such a login is refused with the existing code `unsupported` (SA 4.12), and only after steps 1 to 7 of SA 4.4 have passed, so an agent that may not use the login learns nothing. This settles the entry "Refusal for a login with no password, owed" of the amendment of 2026-12-23 on the serialization of the version payload.
- **PD-10 elsewhere.** PD-10 stays in force for every other case: a Never record, an unknown one, an empty place and an imported place not yet confirmed give the identical `nothing_available` reply, whether or not a password is stored.
- **One more test vector.** The list "Vectors needed, not written here" of the same amendment names cuts after 0, 1, 2 and 3 bytes of a length prefix and inside its content. It also needs a payload cut after all 4 bytes of a length prefix whose content is not empty. This only adds a case; the list and the layout it tests stay Proposed until that amendment is accepted.

**Security implications.** The rule of PD-10 that refusals look the same is narrowed for this one case, by the owner's decision. No other guard is loosened, and no security claim is added (SEC 11 unchanged).

**Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-135). UNVERIFIED in the repository, since the chat is not in it.

## Amendment (2026-12-24): the canary item of setup (Proposed)

Proposed; it needs the review of ADR 0042. It is accepted only together with the amendment of 2026-12-23 on the serialization of the version payload, which is pending PRD OQ-143, OQ-160, OQ-161 and OQ-174, and with the ADR 0016 amendment of this date on the canary item in the policy digest. One part, the check before each backup, also waits for PRD OQ-173, as "The canary check" says. It applies to 0.1 only. With the serialization amendment it completes entry 2 of "Work owed before build" of ADR 0016. "Rule n" means a rule of the ADR 0016 amendment of 2026-12-13, also Proposed.

**Problem.** Setup seals one item, the canary, before the vault holds any record, and setup, restore and migration open it to show that the value key opens a sealed value (ADR 0015; SA 5.3.1, 5.4, 5.7 and 6.2). No record gives its item type or its plaintext, and the payload decoder accepts only the item types 1, 3 and 8.

**Item type (proposed choice).** 9, `canary`. It belongs to the vault itself. It is none of the kinds of record that 0.1 offers, however PRD OQ-174 is ruled, and it appears in no kind that a request can name or a reply can show.

**Payload, always the same 24 bytes (proposed choice).**

| # | Field | Encoding (rule n) | Bytes |
|---|---|---|---|
| 1 | Payload version, value 1 | u8 format version (rule 6) | `01` |
| 2 | Item type, value 9 | u8 (rule 6) | `09` |
| 3 | Name, the text `kexat setup canary` | Text (rules 7 and 11) | `00000012`, then `6b657861742073657475702063616e617279` |

There is no field 4. The bytes follow from the payload version and fields 1 to 3 of the serialization amendment, and field 3 is there because each version holds the name, which PRD OQ-161 decides. If a ruling changes one of these three fields, this payload is written again before this amendment is accepted. The payload is public: every vault has the same one, and it is no secret. The value seal does not need a secret plaintext, and the stored form still differs from vault to vault, because the key, the nonce and the identifiers differ.

**The rows (proposed choice).** A vault holds exactly one item of type 9, with one version, number 1, which is its current version. The table gives the one allowed value of each stored field. The payload is sealed as any other version is (ADR 0013). Setup writes both rows before it computes the first anchor MAC. Through the policy digest that MAC covers the canary's item id, type, status, guard level, mark, injected header and places (ADR 0016). It covers no other field of the item row and nothing of the version row. The canary check below compares those with the values of the table. The canary is never changed, deleted or given a second version. A rotation seals the same 24 bytes again under the new value key and keeps both identifiers, as for every other version.

| Row | Field (SA 5.1; the field table of this ADR; ADR 0059 items 3, 10 and 26) | Allowed value |
|---|---|---|
| Item | Item id | A random identifier like any other |
| Item | Type | 9 |
| Item | Name | `kexat setup canary`, as in the payload |
| Item | Status | Active |
| Item | Guard level | Free |
| Item | Mark, the 0.1 form of the hand-over switch | Blind |
| Item | Owner-only flag | Not set |
| Item | Current version id | The id of the one version |
| Item | Created by | Owner, because setup is an owner action |
| Item | Injected header and prefix, fill match mode, expiry date, import fingerprint | Absent |
| Item | Deletion log entry, which SA 5.1 gives a deleted item | Absent |
| Item | The record fields of an SSH key (key algorithm, public key and its fingerprint) and of a passkey (credential id, relying party id, user handle and algorithm) | Absent, as for every item of another type |
| Version | Version id | A random identifier like any other |
| Version | Item id | The id of the canary item |
| Version | Number | 1 |
| Version | Created at | Any: it is the time of setup, and the check compares it with nothing |
| Version | Origin | Vault-generated |
| Version | State | Current |
| Version | Creating session | Absent |
| Version | Agent-exposed flag and its log entry | Not set, and absent |
| Version | Sealed payload | The stored form of ADR 0013 for the 24 bytes above. Its length is the length of that plaintext plus the format byte, the nonce and the tag, each at the width that ADR 0013 gives it. The nonce width is open (PRD OQ-109), so no total is written here. The bytes differ from vault to vault, so step 2 of the check compares only the length; steps 3 and 4 check the content |
| Place | Any row that carries the canary's item id | None exists |

The table names every field that these records give the two rows. An amendment that adds a stored field to one of them also gives its value for the canary.

**Encoder and decoder.** The encoder takes no input for this type: it writes the 24 bytes above. When the row's type or field 2 is 9, the decoder accepts exactly these 24 bytes in a row of type 9 and refuses everything else with a typed error. The list of accepted item types of the serialization amendment becomes 1, 3, 8 and 9, and every other refusal there stands. If PRD OQ-174 is ruled against item type 8, then 8 is refused as well and type 9 keeps its number, as in the ADR 0016 amendment of this date.

**The canary check.** Where a record asks for the canary to be checked, read or decrypted, the core does all of these, in this order, and any failure is a failure of the canary check with a typed error:

1. The database holds exactly one item of type 9. Where a manifest is at hand, its `canary_item_id` (ADR 0015) equals the id of that item.
2. Exactly one version row carries the id of that item, no place row carries it, and every stored field of the item row and of the version row has the value given under "The rows".
3. The sealed version opens under the value key being tested, with the associated data built from the identifiers of its rows (ADR 0013).
4. The plaintext is the 24 bytes above.

- **Setup.** In the check of the first backup (SA 6.2 step 8), the value key is the one unwrapped from the manifest. On a failure setup stays unfinished, as that step says.
- **Restore.** Beside the check before each backup that a restore writes, the check runs at three points: on the chosen snapshot, with the value key unwrapped from its manifest, before any change delta is applied and before anything of the new generation is built (proposed: SA 6.14 step 4 does not name it today, while SA 5.4 says that the restore path runs it); on the new generation before its commit (SA 5.3.1); and on the new backup in its test (SA 6.14 step 6), as setup does. A failure refuses that snapshot, that generation or that backup; nothing is repaired and no other key is tried.
- **Migration.** The check runs in the new generation before the commit (SA 5.7).
- **Before each backup (proposed; not in force until PRD OQ-173 is ruled).** The pre-encryption check of SA 5.4 gains one step, for a snapshot and for a change delta: steps 1 to 4 above, on the open database and with the value key in memory. Without this step, a canary damaged in that database would be found only at a migration or at a restore, and a restore would then refuse every snapshot written since the damage.
    - **A failure** has the outcome of every other failed pre-encryption check (SA 5.4 and SA 8). The core writes nothing and keeps the files it has, 0.1 shows the failed-backup line of ADR 0059 (its amendment pending PRD OQ-165), and the state becomes `degraded` with the reason "database damaged". At the first backup of setup no vault is in force yet, so a failure there leaves setup unfinished, as a failed check of that backup does (SA 6.2 step 8).
    - **The way out** is the restore of the last good backup, whose own canary passes. Point 5 of the ADR 0059 amendment of 2026-12-22 on restore over a live vault (Proposed, pending PRD OQ-173) stops a restore when the vault in force opens but its last snapshot cannot be produced, and with this step a vault whose one fault is its canary would always end there. For that point, a failed canary check of the vault in force therefore has the same effect as a failed integrity check: the restore goes on without a last snapshot once the owner has confirmed a second time. The text that asks for this confirmation names the damage and the missing snapshot, and makes no statement about the records, which this check does not test. As with a vault that does not open, changes made since the last good backup are gone.
    - **Dependence on PRD OQ-173.** The step and the second confirmation belong together. Should the ruling drop the confirmation, the pre-encryption check stays as SA 5.4 has it today, because a restore could then not leave `degraded`; the step can be proposed again once a record lets such a vault be restored.
- **The self-test of the backup pipeline** (SA 5.4) puts a canary of this form into its synthetic database.
- **Change deltas.** The canary never changes, so a change delta never carries it. The reader knows the canary's two identifiers from the snapshot at the start of the chain, which has passed the check, and it refuses the whole delta, before it applies any row of it, when the delta holds one of these:
    - an item row of type 9, whatever its item id;
    - an item row with the canary's item id, whatever its type;
    - an item row whose current version id is the canary's version id;
    - a version row with the canary's item id or the canary's version id;
    - a place row with the canary's item id.

  A delta refused for one of these reasons ends the chain at that point, as a gap does (SA 6.14): the restore keeps what the snapshot and the earlier deltas gave, applies no later delta, and names the records whose latest changes are lost. For any other refusal of a delta, this amendment sets no outcome. *Note (2026-12-31): the chain ends only when the refused delta continues the snapshot, and only for the deltas that point 2 of the ADR 0015 amendment of 2026-12-30 on how a restore applies change deltas leaves out with it. In every other case the refused delta alone is left out. Point 7 there says what is named as lost.*

**What the check shows, and what it does not.** It shows that the value key opens a value sealed under the same key, and that the item, version and vault identifiers reached the seal unchanged. It says nothing about any other record: a damaged payload elsewhere is found only when that payload is opened.

**No agent request reaches it.** The kinds that a request can name are a closed set, and type 9 is not in it.

- A create, with or without a password that Kexat generates, and an import row can never give this type. Such a row or request is refused as one with an unknown kind.
- Search, list and the list of deleted records never return the canary and never count it.
- A request of any kind that names the canary's item id or version id gets the answer that an unknown id gets, with the same log entry shape (PD-10). This covers every use, reveal, hand-over, edit, new value, delete, restore and return from deletion.
- The canary takes part in no match that a create or an import makes against the vault's records, and a record may have the same name.
- It spends no write limit and no undo budget, because no agent writes it. Setup writes no "record created" entry for it.
- No command of 0.1 for the owner lists it either. The format document under `docs/format/` describes it, so that a person who opens a backup by hand knows what the item is.

If the filter on the type ever failed, the item would still have no place and no header, and it would be marked blind, so no use could send it or show it.

**Options considered.**

- An ordinary `api_key` with a generated value: rejected, because an agent could see it, change it or delete it, and restore would then fail for a vault that is sound.
- The canary as a field of the Vault row, outside the items: rejected. It would need no filter, but ADR 0013 seals it "like any other version" and the manifest names it by item id, and a separate field would test a second code path and not the one that every secret uses.
- A random plaintext: rejected, because the check would then rest on the tag alone or need a stored copy to compare with. A fixed one also tests the payload decoder.
- A canary with a field 4 that holds a fixed value: rejected, because it adds bytes and tests nothing that the name does not.

**Security implications.** No guard is loosened. A fixed plaintext gives an attacker who guesses a value key a way to test the guess, but the tag of every sealed value already gives the same test, and the value key is derived from 256 random bits. A public plaintext also changes what a repeated nonce would cost. If the canary and another version were sealed under one value key with the same nonce, the two ciphertexts would give the first 24 bytes of that version's payload directly, and not only the XOR of the two payloads: its type, the start of its name and, with a short name, the start of its secret. The canary adds one seal under each value key, so it hardly changes the chance of a repeat. Which nonce the seal uses is PRD OQ-109 and is not decided here. No label, key or construction is added, and no security claim is added (SEC 11 unchanged).

**Evidence.**

- What asks for the canary, and which steps read it: ADR 0013 (byte-layout amendment of 2026-12-22, item 5), ADR 0015 (Security and operational implications; manifest field 13), and SA 5.3.1, 5.4, 5.7 and 6.2. VERIFIED by reading the records, 2026-12-24. SA 6.14 does not name the canary, so the checks at its steps 4 and 6 are proposed here. The pre-encryption check of SA 5.4 does not name it either.
- What a failed pre-encryption check leads to: SA 5.4 and the rows "Corrupted database" and "Backup pipeline regression" of SA 8. That a restore over a vault that opens stops when its last snapshot cannot be produced: point 5 of the ADR 0059 amendment on restore over a live vault. That a restore stops at the first gap in the chain: SA 6.14. VERIFIED by reading the records, 2026-12-24.
- The 24 bytes: VERIFIED by local computation, 2026-12-24. It is the layout worked out once, not a test vector checked against a second implementation.
- That the tag of ChaCha20-Poly1305 lets anyone who holds the key test it: RFC 8439 section 2.8, where decryption compares the calculated tag with the received tag and the message is authenticated only if they match. VERIFIED, https://www.rfc-editor.org/rfc/rfc8439.txt , 2026-12-24.
- That a repeated nonce gives both messages the same keystream and reveals the XOR of the plaintexts: RFC 8439 section 4, under "Consequences of repeating a nonce". VERIFIED, the same source and date. With one plaintext known, the other follows from that XOR as far as the known one reaches.

**Consequences.**

- **Vectors needed, not written here.** They wait for M1 (spike F5/SP-10) and are checked against a second implementation (ADR 0042). The payload; one sealed canary with a fixed key, nonce and identifiers. Refusals by the decoder: the payload in a row of type 1; the payload of an `api_key` in a row of type 9; one byte of the name changed; the payload one byte short and one byte long; payload version 0 and 2. Refusals by the canary check: no item of type 9, and two; a manifest that names another item; a second version; a place for the canary; each field of the item row and of the version row with one allowed value, given another value in turn (a number other than 1 and a current version id that is not that of the version included); a sealed payload one byte short and one byte long; a wrong value key; and, each sealed with the right key and identifiers and run through the whole check, 24 bytes with one byte of the name changed and a valid `api_key` payload. Refusals of a change delta, one for each form that "Change deltas" lists, among them an item row with the canary's item id under type 3. Each of these deltas holds a valid row of another item ahead of the refused row, and the expected result is a typed error with no row of the delta applied and the chain ended there. *Note (2026-12-31): for a delta that does not continue the snapshot, the delta alone is left out and the chain goes on (ADR 0015, amendment of 2026-12-30 on how a restore applies change deltas, point 2).* In the refusal vectors of the serialization amendment, for the decoder and the encoder, item type 9 becomes item type 10.
- **Tests, not vectors.** Each agent request that takes an id, sent with the canary's item id, with its version id and with an id that was never issued, gives the same reply and the same shape of log entry. Search, list and the list of deleted records of a new vault are empty. A create, a create with a password that Kexat generates and an import row that give the canary's type are each refused as one with an unknown kind, and the vault still holds exactly one item of type 9. A create, a create with a password that Kexat generates and an import under the name `kexat setup canary` each succeed and do not match the canary. Setup writes no "record created" entry for the canary and leaves every write limit and undo budget unspent. No owner command of 0.1 lists it. A canary that fails the check gives the stated outcome in each place that runs it:
    - setup stays unfinished;
    - restore refuses the chosen snapshot and builds nothing;
    - restore refuses the new generation and does not commit it;
    - the test of the new backup fails, and no old backup file is deleted;
    - migration does not commit;
    - the self-test of the backup pipeline fails;
    - only once PRD OQ-173 is ruled so that the check before each backup is in force: a snapshot and a change delta of a vault with a damaged canary are each not written, every older backup file stays, the failed-backup line shows and the core enters `degraded`.

  Under the same condition on PRD OQ-173, a vault whose one fault is its canary is restored on the same Mac: the last good backup commits after the second confirmation, and the text shown before it names the damage and the missing snapshot and does not call any record lost.

  A restore whose chain holds a delta refused under "Change deltas" ends with the state before that delta, applies no later one and names the records whose latest changes are lost. *Note (2026-12-31): this holds in the case, and for the deltas, that the note under "Change deltas" names. For a history that holds the refused delta, the state reached lies before the first entry of the refused delta above the snapshot. Another history can reach further.*

  After a rotation the vault holds exactly one item of type 9 with the same item id, version id and 24 bytes, which open under the new value key and not under the old one.
- **Dependents at acceptance.** ADR 0013 (item 5 of its byte-layout amendment and "What stays open" point here); SA 5.1 (the item types); SA 6.2 step 6 (the canary is sealed before the anchors are computed) and step 8, SA 5.3.1, 5.4 and 5.7 (the canary check is the one above, and the pre-encryption check of 5.4 gains it); SA 6.14 steps 4, 5 and 6 (restore runs it) and its 0.1 paragraph (a refused delta); SA 8 (a canary that fails before a backup); point 5 of the ADR 0059 amendment on restore over a live vault, together with PRD OQ-173; IMPLEMENTATION_PLAN 6.1 (the item types), 6.2 and the F5/SP-10 row of its section 2; TESTING_STRATEGY 6.7 (requests that name the canary), 7.3 (a damaged canary and a refused delta), 7.5 (the check before a backup and the self-test) and 7.6 (migration), as its section 14 applies them to 0.1, and in that section the row "6.7 and 6.12", whose 0.1 column says "None" today and gains the tests of 6.7 for requests that name the canary; and the format document under `docs/format/`.
- **Later releases.** A new payload version, or a new kind of guard, states what the canary's form becomes. Type 9 is not reused.

## Amendment (2026-12-24): an edit raises the version number

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-148), with its approval comment that names the head commit of the pull request that adds this section, together with the amendment of the same date to ADR 0059 on the version check for `edit_item`. It answers PRD OQ-161 in part and applies to 0.1 only. Everything above stays as written and is read with this amendment.

**Decision.** An accepted edit of a record raises the record's version number, as a change of the value does. This accepts Rule 6 of the amendment of 2026-12-22, "the version number, and the name in each version", as far as the number goes.

**Reason.** The version check of ADR 0059 compares the number that a caller names with the record's current number. If an edit left the number as it was, two edits that name the same number would both pass, and the later one would overwrite the earlier one unseen.

**What stays open.** Rule 5 of that amendment (an agent may learn the number), the fields that an edit may change, whether an edit keeps the earlier version, what a version holds of the name, and whether 0.1 has notes and custom fields stay Proposed, pending PRD OQ-161. The serialization of the version payload stays Proposed too, pending PRD OQ-143, OQ-160, OQ-161 and OQ-174 and the review of ADR 0042.

**Security implications.** No guard is loosened, no field becomes readable to an agent and no security claim is added.

## Amendment (2026-12-30): the fifth field of the associated data (Proposed)

Proposed; it is accepted only with the ADR 0013 amendment of 2026-12-22 on the byte layout of the value seal, whose dependents name it. Rule 2 lists four fields of the associated data: the label, the vault id, the item id and the version id. That amendment adds the format byte as the fifth and last one. Rule 2 is read with it. Nothing else changes.

## Amendment (2026-12-30): the kinds of a record and the edit of a record (PD-178, PD-179)

**Rejected (PRD PD-178).** The amendment "The type `environment_value`" (2026-12-22). Wherever this ADR names that type (the closed set of types, item type 8 of the version payload with its field 4, its two rows of the fields table and its vectors), read it as absent. The payload has item types 1 and 3 and, for the canary, 9 (amendment of 2026-12-24, Proposed). Type 8 is refused by the encoder and the decoder, and a vector holds this refusal. The number is given to nothing else.

**Types and the encoder.** The encoder of a record takes type 1 or 3 with the fields of that type. It refuses 0, 2, 4 to 9 and every higher number, and nothing is sealed. The canary has no fields to hand over: its 24 bytes come from a form of its own that takes no input (amendment of 2026-12-24), so a type 9 that comes with fields is refused like any other. In the same way the decoder accepts a payload of type 9 only for a row of type 9 and only as those 24 bytes. Where the amendment of 2026-12-23 lists the types that are refused in its vectors, read 0, 2 and 4 to 10, for the encoder and for the decoder; the decoder refuses 9 in a row of any other type.

**Accepted (PRD PD-179),** for 0.1, with their text unchanged. Where one of them, or a text elsewhere, calls it Proposed or pending PRD OQ-161, read: accepted.

- "The version number, and the name in each version" (2026-12-22): rules 5 and 6 and the name in each version.
- "The name joins the open payload serialization" (2026-12-22).
- In "Serialization of the version payload in 0.1" (2026-12-23), the choices that this question held open: the name as field 3, and no field for notes and custom fields.

**Not accepted here.** The byte layout of the payload and of the canary item. Both stay Proposed until the design pass of F5/SP-11 has judged them, and the username stays with PRD OQ-160. With the ADR 0013 amendment of 2026-12-30 the sealed canary item has 65 bytes: 24 of payload and 41 of format byte, nonce and tag. The cipher of rule 2 follows the ADR 0013 amendment of 2026-12-30.

**Security implications.** One kind of record that agents could read is gone, so less can be read. An agent learns the version number of a record that it can look up. No guard on a blind value changes, and no security claim is added.

## Amendment (2026-12-30): the stored numbers of two fields, and no state of a version in 0.1

Accepted 2026-12-30 by the CTO session as an engineering matter under PRD PD-112, with its approval comment that names the head commit of the pull request that adds this section. It applies to 0.1.

- **Numbers.** SA 5.1 names the values of two fields and gives them no number. They get one in the order of SA 5.1, as ADR 0016 does for its fields. 0 and every other number is refused, when a row is written and when it is read. A number keeps its meaning for good: a later release adds numbers and never gives an old one to another value. Tests: each number of the table is stored and read back; `created by` 0 and 4 and `origin` 0 and 5 are refused.

  | Field | Numbers |
  |---|---|
  | Item, created by | 1 owner, 2 agent, 3 import |
  | Version, origin | 1 owner, 2 agent-typed, 3 vault-generated, 4 import |

  No digest, MAC or seal covers them.
- **No state of a version.** SA 5.1 gives a version the state current, pending generated, not confirmed or cleared. Release 0.1 stores none. The item row names its current version, and every other version is an earlier one. The other three states belong to actions that 0.1 does not have. No action of 0.1 changes a state, since none is stored. This says nothing on the other fields of a version: when the agent-exposed flag is set and when a payload is sealed again stay with their own records.
- **The canary.** The table of the amendment of 2026-12-24 lists the state of the canary's version. The check compares only fields that 0.1 stores, and the current version id of the canary's item row already names that version.

**Security implications.** No guard changes, and no security claim is added.

## Amendment (2026-12-30): who made a value in 0.1, and the agent-exposed flag

Accepted 2026-12-30 by the CTO session as an engineering matter under PRD PD-112, with its approval comment that names the head commit of the pull request that adds this section, except for item 4. Item 4 is about what 0.2 shows the owner on values that 0.1 stored, and that is a decision of the maintainers (PRD OQ-212). It stays Proposed, and nothing may be built on it before their yes. Their answer is due before the code of the migration to 0.2 is written, because that code would be the first to act on it. The code of 0.1 need not wait: its rows are the same under both answers. This section applies to 0.1 and to the migration to 0.2.

**Context.** SA 5.1 gives a version the agent-exposed flag and the log entry that set it, and SA 6 sets the flag on a stored version at a hand-over. In 0.1 the mark of a record is fixed at save and stands in place of the label (ADR 0059 item 10; AC-74 replaces AC-19 and AC-51). No text says whether 0.1 stores the flag all the same, and a flag that is set later would be the one update of a version row.

**Decision.**

1. **No flag in 0.1.** A version row holds neither the flag nor its log entry, and no step of 0.1 sets one. Each hand-over is still logged (AC-74). So in a committed generation a version row of 0.1 is inserted once. The database refuses to update it, to delete it, and to insert a row whose version id, or whose item id and number, is there already. The last one matters because SQLite's `INSERT OR REPLACE` can remove the old row without running the triggers for a deletion. For the same reason the table has no key but these two: it is a `WITHOUT ROWID` table, since a replacement through SQLite's hidden row number would get past a check of the two keys. While a generation is being built, a step may change version rows before its commit, and only so: a step that seals the values again (a restore, a new recovery key; ADR 0016, ADR 0059) replaces the sealed payload and no other field, and a migration changes what its own record names.
2. **What `created by` and `origin` say in 0.1.** To the core, the owner and an agent look the same (ADR 0059 item 4). A record or a value that comes in by an ordinary save therefore gets the numbers of an agent: `created by` 2 and, if the value was not generated by Kexat, `origin` 2. The numbers of the owner are used only for a root step. The canary is one with a value that Kexat generates: its `created by` is 1, and its `origin` is 3. An import gives 3 and 4, and a value that Kexat generates gets `origin` 3.
3. **A version with a copied value** takes the `origin` of the version that it copies. This holds for a restored version and for one that is made because another field of the record changed, such as its name, its username or its TOTP seed.
4. **The migration to 0.2** (Proposed, PRD OQ-212) puts the flag on all versions of the records of type `login` and `api_key` that it finds. A login could be fetched by any agent in 0.1. For an API key, 0.1 does not know whether the owner or an agent typed or imported it (item 2), and Kexat generates none (SA 4.5.1). The canary stays without the flag. The migration decides by the type alone, which each item row holds, so 0.1 need not store anything more for a yes. It does not use `origin`, and it does not search the log, where an entry can be missing. The flag is only shown: a value that has it can be used as before. A finer rule, which flags only what an agent has really seen, is not possible for these values. The log of hand-overs would be its one source, and that log can have gaps. 0.1 cannot record more either: at its socket, a request of the owner and one of an agent look alike.
5. **No text of 0.1 tells the owner that an agent made a value** because of these numbers. `kexat list` and the notice of a change show the label of the calling program (ADR 0059 item 24), as before. How 0.2 shows a value from 0.1 whose author is not known is left to the work on 0.2.

**Tests.**

- A save, an import, a generated password and the canary give the numbers above.
- A restored version, and one made by a change of the name, of the username or of the TOTP seed, has the `origin` of its source, for each of the numbers 2, 3 and 4.
- In a committed generation an `UPDATE` and a `DELETE` are refused, and so are an `INSERT`, an `INSERT OR REPLACE` and an `INSERT` with `ON CONFLICT DO UPDATE` for each collision on its own: the same version id with another item id and number, and the same item id and number with another version id. The old row is unchanged each time. An insert that names a row number fails, because the table has none. The same tests pass on every kind of generation: one from a setup, a restore, a new recovery key and each migration.
- On each of these kinds the schema of the version table has exactly the columns that SA 5.1 names for 0.1, so no agent-exposed flag and no log entry that set it. It has exactly two unique keys, the version id and the pair of item id and number, and no other unique index.
- A hand-over leaves every version row unchanged, byte for byte.
- After a step that seals the values again, every field of every version row but the sealed payload equals the one before.
- For the migration to 0.2, if the answer to PRD OQ-212 is yes: a `login` and an `api_key`, each with several versions and with each number of `origin`, have the flag on all versions, and the canary does not have it.

**Security implications.** With item 4 some values have the flag although only the owner typed or imported them. In return, no value that an agent typed, received or was handed in 0.1 comes over without it. No guard changes, and no security claim is added.
