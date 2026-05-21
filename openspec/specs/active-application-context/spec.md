# active-application-context Specification

## Purpose
TBD - created by archiving change capture-active-application-context. Update Purpose after archive.
## Requirements
### Requirement: Active application context snapshot
The system SHALL capture a best-effort active application context snapshot once at the start of each voice session. The snapshot SHALL be captured before Nyvox-owned windows can become the apparent target, SHALL be attached to that session, and SHALL NOT block dictation if context capture is unavailable or incomplete.

#### Scenario: Snapshot captured at recording start
- **WHEN** the user starts a voice session
- **THEN** the system captures the active application context for that session before showing or focusing Nyvox-owned UI as the target

#### Scenario: Context capture unavailable
- **WHEN** the platform cannot provide active application context because an API is unsupported, permission is missing, or no foreground target exists
- **THEN** the session continues recording and the snapshot records an unavailable status with a stable fallback reason

#### Scenario: Nyvox is the active target
- **WHEN** the captured foreground target is a Nyvox-owned window
- **THEN** the snapshot records the target as Nyvox and the system does not build a provider-bound context prompt for that session

### Requirement: Bounded L1 and L2 context fields
The active application context snapshot SHALL be limited to L1/L2 metadata: platform, app name, bundle identifier or executable identity, process id, foreground window title, focused element role, focused element subrole, capture status, and fallback reason. The system SHALL NOT query or capture separate URL APIs, page contents, selected text, cursor-near text, document snippets, clipboard contents, raw audio, or transcript text as part of this context snapshot. A window title MAY itself contain sensitive strings such as URLs, file paths, issue names, or document titles; the system SHALL treat the title as bounded active context governed by the active-title sharing setting and disclosure.

#### Scenario: L1 app identity captured
- **WHEN** the platform exposes the foreground application identity
- **THEN** the snapshot records app name, bundle identifier or executable identity, and process id when available

#### Scenario: Window title captured
- **WHEN** the platform exposes a foreground window title
- **THEN** the snapshot records that title as the current title

#### Scenario: Focused role captured when available
- **WHEN** the platform exposes a focused element role and subrole without reading target text content
- **THEN** the snapshot records the role/subrole metadata without recording the element value or surrounding document content

#### Scenario: Rich content APIs are not queried
- **WHEN** the active target contains a URL, selected text, nearby document text, clipboard contents, or editable field contents
- **THEN** the context snapshot excludes that rich content by not querying those APIs, while the foreground window title remains the only target text eligible for bounded context capture

#### Scenario: Title may contain sensitive strings
- **WHEN** the foreground window title includes a URL, file path, issue name, or document title
- **THEN** the system treats that value as a window title, not as separately queried page/document content, and applies the active-title sharing setting before sending it to a provider

### Requirement: App-and-title context prompt
The system SHALL build at most one provider-bound context prompt fragment from the active application context, stating the foreground application name and the current window title verbatim, and only when active-title sharing is enabled. The fragment SHALL be neutral and SHALL NOT classify the app/site, infer the user's task, or instruct the model how to write. Invisible control/bidi-format characters SHALL be stripped from the app name and title before sending; the captured snapshot retains the raw values for diagnostics. The fragment SHALL be gated on a non-empty title; the application name line SHALL be included only when an app name was captured.

#### Scenario: Context prompt built
- **WHEN** active-title sharing is enabled and a session snapshot has a non-empty current title and the target is not Nyvox
- **THEN** the context prompt fragment is a neutral statement of the foreground app and title, for example a lead line followed by `App: <app>` and `Title: <title>` lines

#### Scenario: App classification omitted
- **WHEN** the current title appears to refer to a website, application, code editor, chat, or document
- **THEN** the system states the app name and title verbatim but does not add inferred instructions such as app category, tone, task type, or reply style

#### Scenario: Context combined with saved prompt
- **WHEN** both a saved recognition prompt and an app-and-title context fragment are sent on a prompt-capable path
- **THEN** the context fragment leads and the saved recognition prompt follows, remaining distinguishable, with no added task/app/tone instructions

#### Scenario: No context prompt
- **WHEN** the current title is empty, unavailable, or omitted because the target is Nyvox
- **THEN** the system does not build a provider-bound context prompt fragment

#### Scenario: Title sharing disabled
- **WHEN** active-title sharing is disabled
- **THEN** the system may capture the app/title for local developer diagnostics but SHALL NOT build or send a provider-bound context prompt fragment

### Requirement: Context prompt delivery diagnostics
The system SHALL record, for each session, whether a context prompt fragment was supported, built, sent, or omitted. Diagnostics SHALL include the recognition model, recognition path, realtime session shape when applicable, exact context prompt text when sent, and a stable omission reason when not sent.

#### Scenario: Context prompt sent
- **WHEN** a title context prompt is sent to the provider
- **THEN** diagnostics record `context_prompt_sent` as true, the recognition path, the model, and the exact title prompt text that was sent

#### Scenario: Context prompt omitted
- **WHEN** a title context prompt is not sent because no title exists, the target is Nyvox, the setting is disabled, or the recognition path does not support prompts
- **THEN** diagnostics record `context_prompt_sent` as false and include a stable omission reason

#### Scenario: Diagnostics copy includes context delivery
- **WHEN** the user copies developer diagnostics for a local session
- **THEN** the copied diagnostics include the captured context snapshot and prompt delivery decision so the user can inspect what was captured and what was sent

