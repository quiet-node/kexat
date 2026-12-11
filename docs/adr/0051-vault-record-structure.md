# ADR 0051: Vault record structure: records are data only and each secret is bound to its place of use

## Status

Proposed 2026-12-11 (maintainers' direction of 2026-12-11; PRD PD-62, PD-67, PD-68). Lifts the record structure out of the SA 5.1 entity table into one home without changing what is already decided; every field that is new relative to SA 5.1 is marked proposed. Holds the owner setting for the starting level of records an agent created (PD-68). Candidate fields beyond the first-release list are open as PRD OQ-70, and the scope of the PD-68 setting as OQ-79; the passkey record (PD-66) is proposed here with its signing algorithm open. Nothing is built for it until it is accepted.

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

**Rule 3: a secret is bound to its place of use.** A value is released only for the place the owner recorded and approved: the exact API host for an API key (C-4, byte for byte, with the port from the record, SA 4.9.1); the SSH host plus its recorded host key and trust source for an SSH key (ADR 0022); the website host for a login or a passkey (ADR 0052). An agent may propose a place (`create_secret`), but it stays pending and unusable until the owner approves it once with Touch ID (`confirm_place`; PD-08, FR-07, FR-27, SEC 4.4); until then it gives the same `nothing_available` reply as an unknown host (SA 4.4 step 5). An imported place is "imported, not yet confirmed" and is unused until the owner confirms it (F2 RT-8, SA 6.2). One delivery precedes that confirmation, by the maintainers' decision (PD-67): at signup the extension fills the value the vault has just generated, once, into the page the agent named; no existing secret is released by it, and every later fill of that record waits for the owner's confirmation of the place as above. Path and method scope are a roadmap item, on demand (PD-70, closing OQ-50).

**Rule 4: the injection point is part of the record and owner-only.** For an API key the header name and prefix are recorded fields, checked against the injected header allowlist and prefix rule at recording and at every injection (SEC 4.8, ADR 0020 amendment of 2026-12-07). An agent may suggest them at creation; they appear in the `confirm_place` statement as agent-written fields (SEC 4.8). Every later change is the owner action `set_injection` with Touch ID (ADR 0037). The courier puts the value only there (PD-59 rule 2).

**Rule 5: agent-readable and owner-only fields, as already decided.** An agent can learn only the name and guard level of matching Free and Ask secrets, by asking by place, plus an opaque handle (PD-10, FR-44); never a username, note or custom field, and a value only through a labelled hand-over the owner switched on (PD-11). Never secrets are invisible. An agent can change only a value (PD-08). Everything else is owner-only. For SSH keys the ssh-agent identity list gives the public key of agent-usable keys to the SSH client (SA 4.7), as any ssh-agent does.

**Rule 6: nothing is overwritten (existing design, restated).** A new value is a new item version and the old one is kept: SA 5.1 makes the Item version table append-only, with the states current, pending generated, not confirmed and cleared, and says that pending generated passwords are always versions (F4 RT-6); PD-21 and FR-30 keep every earlier version until the owner clears it with Touch ID; `restore_version` appends a copy rather than reviving a row (SA 6.20, ADR 0037). A change made by an agent stays pending until the owner confirms: PD-08, FR-28 and SA flow 6.6 hold an agent-typed value in its own Touch ID request, and PD-67 saves a signup password as a pending version that becomes current only when the owner confirms, the agent's own report not being evidence. Stated mismatch, not decided here: PD-08 and FR-28 let a vault-generated value on Free become current with no popup (SA 4.5), so the maintainers' note of 2026-12-11 that every agent change stays pending does not match the documents for that case; it is carried in PRD OQ-62.

**Vault setting: starting level of records an agent created (PD-68).** A record an agent created, through `create_secret` or a signup (PD-67), starts at Ask (PD-09, FR-05). The vault has one owner setting, "accounts created by agents start as Free", off by default; when it is on, such records start at Free. There is no other switch: no per-agent, per-session or per-type variant, and a global "skip all approvals" switch is rejected for good (PD-68, FR-06). The setting changes only the starting level: an agent still never chooses a level (PD-09), an agent-proposed place still stays pending until the owner approves it with Touch ID (rule 3), the agent write limits (ADR 0028) and the label rules (PD-09, FR-49) are unchanged, and Never stays invisible. Turning it on gives agents more, so under PD-06 it is an owner action with Touch ID, owner socket only, logged; turning it off needs none. Recommendations, not decided: (a) when the owner turns it on, Kexat shows the plain warning that ADR 0052 requires on Free for website logins and passkeys; (b) PD-68 says "accounts"; this ADR reads it as every record an agent created, as PD-68's first sentence says, and whether an API key an agent adds is included is PRD OQ-79 (recommended: website logins created at signup only, since a Free API key is usable by any agent with no popup); (c) the setting is stored with the vault's other policy rows where agents cannot edit them (PD-06).

**Fields per type for the first release.** "Sealed" means inside the version payload of rule 2; "record" means a row field in the SQLCipher database. Fields marked *proposed* are new relative to SA 5.1; the rest restate SA 5.1, SA 4.5, SEC 4.8 and the PRD.

| Type | Field | Where | Who can read or change it |
|---|---|---|---|
| Every item | item id, type, status (active, pending owner confirmation, deleted), created by, current version id, owner-only flag (RSA and, until OQ-61, ECDSA SSH keys) | record | Owner reads; the core sets |
| Every item | name | record | Agent reads (PD-10); owner changes |
| Every item | guard level, hand-over switch | record | Agent reads the level only through `find_secrets` (PD-10); owner changes (PD-08, PD-11) |
| Every item | notes (*proposed* as an item field; today implied by import "with every field intact", FR-45) | sealed | Owner only |
| Every item | custom fields: name, typed value (text, hidden, boolean), each inert data (*proposed* placement) | sealed | Owner only (FR-45) |
| Every version | version id, number, created at, origin, state, creating session, agent-exposed flag and its log entry | record | Owner reads (SA 5.1) |
| API key | value | sealed | Agent may set a new value (PD-08); not returned to agents except by a labelled hand-over (PD-11) |
| API key | place: exact host and port (C-4) | place of use | Owner only; agent may propose (rule 3) |
| API key | injection header name and prefix | record (SA 5.1) | Owner only; agent may suggest at creation (rule 4) |
| SSH key | private key | sealed | Not returned to agents except by a labelled hand-over (PD-11) |
| SSH key | key algorithm (*proposed*), public key and its SHA-256 fingerprint (*proposed*, derived from the private key at creation or import and checked against it) | record | Owner reads; the SSH client receives the public key through the identity list (SA 4.7) |
| SSH key | places: SSH host plus recorded host key and trust source | place of use | Owner only (ADR 0022, `record_host_key`) |
| Website login | password; authenticator seed (`totp_uri` parsed in the helper as data) | sealed | Password: not returned to agents except by a labelled hand-over (PD-11); whether a hand-over includes the seed is open (OQ-58) |
| Website login | username (*proposed*: sealed, since PD-10 keeps usernames from agents); required for a record created at signup (PD-67) | sealed | Owner only; the agent supplies it at signup and cannot read it back |
| Website login | place: website host or host list; fill match mode (exact host default; a base-domain opt-in, PD-34 (d), is open as OQ-74), used only when fill ships | place of use | Owner only; agent may propose (rule 3) |
| Passkey | private key (*proposed*), with credential id, relying party id, user handle and algorithm (*proposed*, named as in the WebAuthn specification; the field set is UNVERIFIED against it until the passkey work); the signing algorithm is open (ADR 0052) | sealed (key); record (the rest) | Key: never returned to agents and never handed over; the vault signs (PD-66). Owner chooses the level (PD-65 (c)). Whether imported passkey items (PD-45 (c)) become usable is open in ADR 0052 |
| Passkey | place: the relying party id as claimed by the extension, which the vault cannot verify (PD-66) | place of use | Owner only; agent may propose (rule 3) |
| Card, note, identity | every imported field, intact | sealed | Owner only, at Never (PD-12, FR-45) |

**What established password managers store (research, 2026-12-11).** Bitwarden has five item types: Login, Card, Identity, Secure note and SSH key, and no API-key type (VERIFIED, https://bitwarden.com/help/managing-items/). Its export item carries `passwordHistory`, `type`, `reprompt`, `name`, `notes`, `favorite`, `fields`, a folder id and, for a login, `uris` (each with `match` and `uri`), `username`, `password` and `totp` (VERIFIED, https://bitwarden.com/help/condition-bitwarden-import/). Its custom fields are Text, Hidden, Checkbox (Boolean) and Linked, where Linked ties the field's value to the item's username or password (VERIFIED, https://bitwarden.com/help/custom-fields/). Its URI match modes are Base domain (default), Host, Starts with, Regular expression, Exact and Never (VERIFIED, https://bitwarden.com/help/uri-match-detection/). Its SSH key item holds a key name, a private key, a public key and a fingerprint; the key material cannot be changed after creation, and "There is no mechanism to specify which key should be used for a given host" (VERIFIED, https://bitwarden.com/help/about-ssh/). 1Password's API Credential category has built-in fields "key name, credential, and hostname", and its Login has "username, password, website, and one-time password" (VERIFIED, https://support.1password.com/item-categories/). Its field types include concealed, OTP, URL, date and month-year (VERIFIED, https://www.1password.dev/cli/item-fields/). Its "Only fill on this exact host" option matches the host including the port, treats `www` as a distinct host and matches no subdomain (VERIFIED, https://support.1password.com/autofill-behavior/). Its SSH agent configuration chooses which keys are offered, while matching keys to hosts is left to the SSH client configuration (VERIFIED, https://www.1password.dev/ssh/agent/config/). All fetched 2026-12-11.

**Candidate fields (open as OQ-70; recommendations only, not decided).**

| Candidate | Seen in | Recommendation |
|---|---|---|
| Port as part of an API key's place | 1Password exact host includes the port | Keep: SA 4.9.1 already takes host and port from the record; state it in the place field |
| Several hosts per API key | Bitwarden several URIs per item | Reject for API keys: one exact host per place (C-4); a second host is a second place the owner approves |
| Match modes beyond exact host (prefix, regular expression) | Bitwarden Starts with, Regular expression | Reject (rule 1); for logins keep exact host with base-domain opt-in (PD-34 (d)) when fill ships |
| Path and method scope | none of the above | Roadmap, on demand (PD-70, closing OQ-50); not in the first release |
| Expiry or review date for a key | 1Password date field type | Optional owner-only date that only shows a reminder to the owner; it never acts (rule 1) |
| Password history | Bitwarden `passwordHistory` | Not needed: versions are kept until the owner clears them (PD-21, SA 5.1) |
| Re-prompt flag | Bitwarden `reprompt` | Not needed: the guard level (Ask, Never) is the per-secret prompt |
| Folders, favourites, tags | Bitwarden folder and favourite | Later, owner-only and never agent-readable; not in the first release |
| Linked custom field | Bitwarden Linked | Import as inert owner-only text; never resolved (rule 1) |
| Attachments and files | Bitwarden attachments, 1Password file field | Not in the first release: new parse surface and size; reconsider with its own ADR |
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

This ADR is the one home of the vault record structure. A record is data only (rule 1); each item version is sealed on its own as ADR 0013 and ADR 0016 decide (rule 2); a secret is released only for the place the owner recorded and approved, and an agent-proposed place stays pending until approved (rule 3); the injection point is part of the record and owner-only (rule 4); agent-readable and owner-only fields stay as decided (rule 5); nothing is overwritten (rule 6, existing design). The first-release fields per type are the table above; fields marked proposed, and the candidate fields, wait for acceptance and OQ-70. The vault holds one owner setting for the starting level of records an agent created (PD-68), off by default, turned on with Touch ID. Passkey records follow PD-66 with the fields proposed above. Later, on demand (PD-70): path and method scope for the API key place. Open, not decided here: the import mapping and the authenticator seed on hand-over (OQ-58), how owner-only items fit the guard levels (OQ-61), whether a vault-generated value on Free stays pending (OQ-62), the candidate fields (OQ-70), whether the PD-68 setting covers API keys an agent adds (OQ-79), and the passkey signing algorithm and imported passkeys (ADR 0052, OQ-80).

## Consequences and accepted compromises

- On acceptance SA 5.1 is read through this ADR for the Item, Item version and Place of use rows, and SA 4.5 (`create_secret`) and SA 6.2 step 10 (import) are rewritten to point here.
- Imported behaviour that rule 1 forbids (regular-expression and prefix match rules, linked custom fields) is kept as inert owner-only text and not honoured; the import summary tells the owner so.
- Adding a type or an agent-usable field needs an amendment to this ADR.
- PRD requirements that will need changing, through PRD section 21 and not in this change: FR-05 and FR-27 (the PD-68 setting), FR-06 (to name the one setting it allows), FR-01 and FR-21 (passkeys, PD-66), FR-45 (notes and custom fields placed in the sealed payload), FR-22 (the port as part of the recorded site), and the import mapping of OQ-58.
- SEC 11: no row is narrowed or added for this ADR. "Records are data only" is a design rule, not a public claim, and is not stated as one unless SEC 11 carries it.
- No new cryptography, no new key and no new HKDF label: rule 2 restates ADR 0013 and ADR 0016.

## Revisit conditions

- The passkey work fixes the signing algorithm and the WebAuthn fields: amend the passkey rows here.
- Path or method scope is requested (PD-70): add the field to the API key place by amendment.
- A request-signing scheme beyond SSH and passkeys is added (PD-70): add its type here.
- Maintainers widen or narrow the PD-68 setting: amend the vault setting here; a second switch is not allowed (PD-68).
- A field is found that an agent can use to steer a code path, read another record or start an action: remove or re-type it, as rule 1 requires.
