# Paseo daemon protocol notes

What `crates/paseo_client` relies on, written against Paseo **0.15.4** (2026-11-14) and
checked against **0.16.2** (2026-11-21), **0.17.3** (2026-11-22), **0.18.1** (2026-11-29),
**0.19.2** (2026-12-05) and **0.21.4** (2026-12-15; see "Changes in 0.20 and 0.21", "Changes in
0.19", "Changes in 0.18", "Changes in 0.17" and "Changes in 0.16" below). Sources: the Zod schemas
in npm `@getpaseo/protocol` (`dist/messages.js`), `@getpaseo/client` (`dist/daemon-client.js`),
and the getpaseo/paseo repository at `42c7b7f` (a 0.15 checkout). "Verified" means observed
against the isolated test daemon (see [development.md](./development.md)) with `paseo_debug` or
the live tests; everything else is read from the sources. Unless a section says otherwise,
what was verified was verified on 0.15.4.

## Changes in 0.20 and 0.21

Compared from the 0.19.2 and 0.21.4 npm packages of `@getpaseo/protocol`, `@getpaseo/client`
and `@getpaseo/server` (in `~/dev/research/npm-0.19.2` and `npm-0.21.4`), and the release notes
of 0.19.3 to 0.21.4. `protocolVersion` in `hello` is still 1. Everything pazedo sends or decodes
keeps its shape; nothing in pazedo changed except the package version it names.

- Gated by client capabilities pazedo does not advertise, so a daemon sends pazedo what it sent
  before:
  - `workspace_waiting_status`: a workspace whose agents are idle but wait on background work,
    subagents or pull request watches has the new `status` `waiting` (between `running` and
    `attention` in priority). Without the capability the daemon sends `running`, which is what
    such workspaces were before. Agents and workspaces also gained `waitingOn` and
    `heartbeatCount` counts (optional, ignored by pazedo).
  - `frame_codecs`: compressed binary frames. The frame transport that replaced the chunked
    transport keeps its opcode (`0x31`), header and start/end flags; only the new "encoded" flag
    needs a negotiated codec.
  - `evolvable_hello_rejection`: `hello.rejected` with any reason string, `accepts` and a
    `message`. Without it the daemon keeps the three old reasons.
- Local credential (0.21.0's "restricted local-credential authentication to direct loopback"):
  the 0.21.4 daemon still admits a matching `localCredential` on any connection
  (`session-admission-auth.js` does not look at the peer); the loopback rule lives in Paseo's
  own apps, which no longer send the credential to a daemon on another address. Pazedo sends it
  to every address of this machine, its Tailscale address included. Read from the source only:
  the test daemon listens on loopback, and the real daemon was not upgraded.
- Optional fields pazedo does not read: on workspaces `branch`, `baseBranch` and `updatedAt`;
  on agents `isUnattended`, `nextTurnPending`; MCP identities on tool calls; checkout status
  `defaultBaseRef`, `baseRefBranch` and `worktreeRelativeCwd`; usage `shortLabel` and
  `refreshDeferred`; file reads `notModified`, `revision` and the file's kind; `totalCount` on
  agent and workspace pages.
- New, none used by pazedo yet: archived workspace and agent lists (`workspace.archive.list`,
  archived heads sync collections, `archivedOnly`/`excludeSubagents` filters and `archived_at`
  sort, features `workspaceArchiveList`, `archiveHeads` and `archivedAgentsFilter`), one
  workspace by id (`fetch_workspace_request`), setting the daemon password live
  (`daemon.auth.password.set`, feature `daemonPasswordManagement`), required plugins, native
  tool references in tool policies, provider snapshot `knownHashes`, and discovery queries
  (feature `discoveryQuery`).
- Behaviour: since 0.20.0 the daemon refuses to start Claude agents with MCP servers (Paseo's
  own) when the machine's Claude Code is older than 2.1.326 ("Update Claude Code to 2.1.326 or
  later"); since 0.20.0 a new worktree without a base starts from the remote-tracking default
  branch rather than the local one.

Verified 2026-12-15 on a 0.21.4 test daemon (started from the release's
`~/dev/research/paseo-app-0.21.4/Paseo.app`; its 0.19.2 home backed up in
`~/.paseo-pazedo-test-0.19.2-backup`): see the Zed v1.32.0 merge in [README.md](./README.md)
for what ran against it.

## Changes in 0.19

Compared from the 0.18.1 and 0.19.2 npm packages of `@getpaseo/protocol`, `@getpaseo/client`
and `@getpaseo/server`. `protocolVersion` in `hello` is still 1. Everything pazedo sends or
decodes keeps its shape; nothing in pazedo changed except the package version it names.

- Checked because pazedo decodes them: usage reports gained a `not_fetched` status (a source set
  to refresh only manually), `refresh` and `retryAt`; pazedo's `UsageReport` already maps unknown
  statuses to `Unknown`. The terminal binary frame code moved to `binary-frames/terminal-wire.js`
  with the same opcodes and layout. `hello`'s `clientType` moved to `daemon-clients.js` with the
  same values; `hello` also takes an optional `clientInfo {name, platform}`, shown in the
  daemon's new list of connected clients (not sent by pazedo).
- Gated by client capabilities pazedo does not advertise (checked in the 0.19.2 server's
  `session.js`): `provider_switch` timeline items (`timelineProviderSwitches`) and timeline
  rewinds and retirements (`timelineRewindOperations`, `agent.timeline.rewind`).
- Client timeouts: new ones for `project.list` (120 s) and workspace script tunnels (35 s), which
  pazedo does not send; the rest are unchanged.
- New, none used by pazedo yet: per-agent message queues (`agent.queue.sync`/`withdraw`/`promote`,
  features `agentMessageQueue` and `nonAgentMessageQueue`; a message sent to a running agent
  defaults to interrupt for non-agent senders); switching an agent's provider mid-conversation
  (`agent.provider.switch.request`, feature `providerSwitching`); tunnels (`tunnel.providers`,
  `tunnel.exposures`, workspace script tunnels); connected clients (`daemon.clients.list`,
  feature `connectedClients`); terminal default colours on creation and a `palette` client
  message (`terminal-palette-ownership`); uploaded image attachments; `shownModels` for
  providers; daemon tool groups in the config; `newWorkspace` on `import_agent_request`;
  `force` on workspace archive requests; `removedDirectory`/`directoryLeftBehind` on archive
  results; `historyDiverged` on reload; `status.usage_report_changed` events.

Verified 2026-12-05 on a 0.19.2 test daemon (started from the release's
`~/dev/research/paseo-app-0.19.2/Paseo.app`; its 0.18.1 home backed up in
`~/.paseo-pazedo-test-0.18.1-backup`): see the Zed v1.31.0 merge in
[README.md](./README.md) for what ran against it.

## Changes in 0.18

Compared from the 0.17.3 and 0.18.1 npm packages of `@getpaseo/protocol` and
`@getpaseo/client`. `protocolVersion` in `hello` is still 1. Everything is additive, and nothing
pazedo sends or decodes changed shape; client capabilities and the terminal and chunking frame
layouts are unchanged.

- Nothing affected pazedo. The only client timeout change is 100 s for
  `fetch_recent_provider_sessions` (the daemon allows 90 s per provider), which pazedo does not
  send. Diff frames gained two highlight styles, `diffAddition` and `diffDeletion` (indexes 21
  and 22); pazedo does not subscribe to diffs.
- The provider manifest marks Copilot `catalogRefresh: "on_demand"` (manifest only, not on the
  wire). Presumably the daemon no longer refreshes its catalog in the background; not checked
  how this shows in `get_providers_snapshot`.
- New, none used by pazedo yet: a network tunnel (feature `networkTunnel`,
  `network.tunnel.create_ticket.request` returning `{ticket, expiresAtMs}`, then a dedicated
  binary WebSocket that opens with `tunnel_hello {ticket}` and gets `tunnel_ready` or
  `tunnel_error`; codec in `@getpaseo/protocol/network-tunnel`); Tailscale control (feature
  `tailscale`, `daemon.tailscale.set.request {enabled, confirmed?}`, and optional `tailscale`
  and `extraListeners` on `daemon.get_status.response`, which also takes `includeProviders`);
  plugin notifications (feature `pluginNotifications`, a `plugin.notification` event that must
  be subscribed via `session.events.set_subscription`, with an optional `open` target of agent,
  workspace or screen); notification preferences on `register_push_token` (feature
  `pushNotificationPreferences`); `machineKind` on `server_info`; `upstreamState`
  (`tracked`/`none`/`gone`/`unknown`), `pullRemote`, `pushRemote` and `firstPushRemote` on git
  checkout status; `launchWrap` on providers; `systemPrompt` on agent profiles (creation only);
  `instructions` in the daemon config's `metadataGeneration` (feature
  `metadataGenerationInstructions`); `cwd` on `hub.execution.agent.validate.request`; a
  `hermesProvider` feature; `archiveOnFinish` among the Paseo tool fields.

Verified 2026-11-29 on a 0.18.1 test daemon (its 0.17.3 home migrated in place; backup in
`~/.paseo-pazedo-test-0.17.3-backup`): the live tests pass, and a dev build loaded the
directory (4 projects, 30 workspaces, 29 agents) with no Paseo warnings in its log. Not
verified: agent and terminal tabs against 0.18.1, and Copilot's catalog.

## Changes in 0.17

Compared from the 0.16.2 and 0.17.3 npm packages of `@getpaseo/protocol` and
`@getpaseo/client`. `protocolVersion` in `hello` is still 1. Everything is additive, and nothing
pazedo decodes changed shape.

- What affected pazedo: Paseo's client no longer times out archive, restore and worktree
  requests, because an archive can wait behind other checkout work on the daemon (each daemon
  stage has its own deadline). pazedo waited 30 s for `archive_workspace_request` and 120 s for
  `project.remove.request`; both now wait 10 minutes.
- `backgroundWork` is `{count, runningCount?}`; an agent counts as running only while
  `runningCount` (else `count`) is above zero. The daemon computes workspace status itself, and
  pazedo shows the background-work list, so nothing changed in pazedo.
- New, none used by pazedo yet: `metrics` on providers' agent rows, `sessionMetrics` on agents
  and `turnMetrics` on timeline rows (provider-formatted label/value pairs); a `queue`
  `activeTurnBehavior` for messages sent by an agent (behind the `agentActiveTurnBehaviors`
  feature and client capability; pazedo sends as a user, so it does not apply);
  `provider.installation.{inspect,check_updates,update,update.subscribe}` (feature
  `providerInstallation`); `checkout.worktrees.list` (feature `checkoutWorktreeList`);
  `docsUrl` on providers; `durationSeconds` on usage windows, `observedAt` and `defaultEnabled`
  on usage reports; `label` and `instanceId` on browser hosts; a `gooseProvider` feature.

Verified 2026-11-22 on a 0.17.3 test daemon (its 0.16.2 home migrated in place; backup in
`~/.paseo-pazedo-test-0.16.2-backup`): the live tests pass, and a dev build loaded the sidebar,
showed a mock agent's question form, sent its answers (the daemon's `permission_resolved` held
them), and archived the agent when its tab closed, with no Paseo warnings in its log. The longer
archive timeout was not exercised: no archive took longer than 30 s.

## Changes in 0.16

Compared from the 0.15.4 and 0.16.2 npm packages of `@getpaseo/protocol` and
`@getpaseo/client`. `protocolVersion` in `hello` is still 1.

- The only change that affected pazedo: `terminals_changed` and `list_terminals_response` have
  an optional `cwd`, and each terminal its own optional `cwd`. `TerminalsChanged::cwd` is an
  `Option` now. `list_terminals_request` and `subscribe_terminals_request` accept no `cwd`
  (pazedo still sends one).
- New, all optional or opt-in, none used by pazedo yet: `backgroundWork: {count}` on agent
  snapshots and `agent.background_work.{list,stop}` requests with an
  `agent.background_work.update` event; background agents (hidden from clients that do not
  advertise the `background_agents` capability, which pazedo does not); provider option
  `controls`/`options` on agents and `provider.controls.list`; `metadata` on agents and
  workspaces with `agent.metadata.update`/`workspace.metadata.update`;
  `workspace.base_branch.set`, `workspace.archive.undo`; `forgeWeb` and `parentWorkspaceId` on
  workspaces; diff subscriptions (`diff.subscribe`, binary diff frames); plugin registry and
  plugin RPC subscriptions; `createdAt` and `isScript` on terminals; timeline freshness checks.
  New binary frame opcodes (diff, plugin) are only sent to clients that ask for them.
- Workspace status (from `agent-state-bucket.js`): an agent with background work counts as
  running, and only an unread error makes a workspace `failed` (a seen error no longer does).

Verified 2026-11-21 on a 0.16.2 test daemon: the live tests pass; `paseo_debug watch` decoded
the directory, agent updates and `agent_attention_required`; `paseo_debug timeline` decoded a
turn, an interrupt (`turn_canceled` then `turn_started`) and the stream; and a dev build loaded
the sidebar, showed an agent's history, sent a message, opened a terminal created from the CLI
(`terminals_changed` push) and ran a command in it, with no Paseo warnings in its log.

## Why the Rust types are hand-written

Generating Rust types from the Zod schemas (export JSON Schema, then
`typify`) was considered. That needs executing the npm package's code, which was not done. More importantly,
the protocol has about 220 inbound and 240 outbound message types, nearly all irrelevant to
pazedo, and it changes often. `crates/paseo_client/src/protocol.rs` models only what pazedo
uses, leniently: unknown fields are ignored, enums have an `Unknown` variant, unmodelled or
undecodable pushes arrive as `ServerMessage::Other` with the raw JSON, and `request_raw` sends
any request. On a Paseo upgrade: diff `dist/messages.js` between versions for the modelled
messages, bump `PASEO_PROTOCOL_PACKAGE_VERSION`, and run the live tests.

## Connection

- URL `ws://host:port/ws` (TCP) or the same path over a Unix socket. `daemon.listen` accepts
  `host:port`, `/path/to/socket` and `unix:///path/to/socket`; default `127.0.0.1:6767`.
- Envelopes. Client to daemon: `{"type":"hello",...}`, `{"type":"ping"}`,
  `{"type":"session","message":{...}}`. Daemon to client: `{"type":"pong"}`,
  `{"type":"hello.rejected","reason":...}`, `{"type":"session","message":{"type":...,"payload":{...}}}`.
- `hello`: `{clientId, clientType, protocolVersion: 1, auth?, appVersion?, capabilities}`.
  Paseo's own desktop, web and mobile apps send `clientType: "mobile"`; so does pazedo. The
  daemon closes a socket that sends no hello within 15 s, and rejects `protocolVersion < 1`.
- The connection is up when `{"type":"status","payload":{"status":"server_info",...}}` arrives:
  `serverId`, `hostname`, `version`, `permissions`, and ~100 boolean `features` (verified).
- Auth: a daemon without a configured password admits every client as owner, without
  credentials, whatever address it listens on (`resolveSessionAdmission` in the 0.15.4 bundle;
  verified 2026-11-14 against the owner's real daemon on its Tailscale address, which has no
  password). With a password, `hello.auth` must be `{kind: "password", password}` or
  `{kind: "localCredential", token}`; the Paseo CLI reads the token from
  `<paseo home>/local-credential` and the password from the host URI or `PASEO_PASSWORD`.
  A refused hello gets `{"type":"hello.rejected","reason":"password_required" |
  "incorrect_password" | "incompatible_protocol"}` and the socket closes. pazedo sends a saved
  password or, to a daemon on its own machine, the local credential (development.md, "Daemon
  password"); verified 2026-11-15 against the test daemon with a password.
- Liveness: send `{"type":"ping"}` every 10 s; any inbound frame proves liveness. The daemon
  closes sockets that stop pinging for 45 s after their first ping. Paseo reconnects after
  `min(1.5 s × 2^attempt, 30 s)` and resets the attempt counter on `server_info`. pazedo uses the
  same values and treats 30 s without any inbound frame as a dead connection.

## Requests and responses

- A request is a session message with a client-chosen `requestId`; the response is a session
  message whose `payload.requestId` echoes it. Response types are listed per request in
  `protocol.rs` (`Request::RESPONSE_TYPE`); they are not always `<name>_response`, for example
  `subscribe_terminals_request` is answered by `terminals_changed`.
- Failures come back as `rpc_error {requestId, requestType?, error, code?}`. An unknown request
  type gives code `unknown_schema` and the connection stays open (verified).
- `agent_permission_resolved` also has a `requestId`, but it names the permission request.
  pazedo's request ids are prefixed `pazedo-`, so they never collide.
- Messages larger than the frame budget are split when both sides support `binary_chunking_v1`:
  binary frames `[0x31, 1, kind (0 text, 1 binary), flags (1 start, 2 end), payload...]`.
  Reassembly is unit-tested; not yet observed from the daemon.

## Subscriptions

With the `owned_subscriptions` capability the daemon pushes nothing unless asked:

- `fetch_workspaces_request` and `fetch_agents_request` with `subscribe: {}` return a snapshot
  plus a `subscriptionId`; later `workspace_update` and `agent_update` pushes carry that id.
  Never send a `subscriptionId`: the daemon assigns it and rejects client-chosen ones.
- Discrete events need `session.events.set_subscription.request {events: [...]}`:
  `project.update`, `agent_attention_required`, `agent_permission_request`,
  `agent_permission_resolved`, `terminal_attention_required`, `status.server_info`, ... (the
  allowed names are `SessionEventSubscriptionSchema`; an unknown name rejects the request).
- `subscription.release.request {subscriptionId}` ends one.
- Subscriptions belong to one socket. After a reconnect, request them again (new ids). With
  `features.directorySync`, sending the previous `sync: {generation, afterSeq}` makes the
  response contain only changes (not implemented in pazedo yet).

Verified live (`paseo_debug watch` while `script/pazedo/paseo-test run` started a mock agent):

1. `workspace_update` upsert for the new workspace (`status: done`).
2. `agent_update` upserts as the agent goes `initializing` → `idle` → `running`, each a full
   agent snapshot; `workspace_update` upserts move the workspace to `running`.
3. `agent_attention_required {reason: "finished", shouldNotify: false}` on the event
   subscription, then an `agent_update` with `status: idle, requiresAttention: true,
   attentionReason: finished`, and the workspace moves to `attention`.

Workspace `status` is a bucket the daemon derives from its agents: pending permission →
`needs_input`, unread error → `failed`, running → `running`, `requiresAttention` →
`attention`, otherwise `done`.

Read and unread (verified 2026-11-15, test daemon): `attention` is Paseo's unread and `done`
its read. Paseo's app clears an agent's attention when the agent's screen gains focus while
the app is visible, unless the reason is `permission` (that lasts until answered), with
`clear_agent_attention {agentId: string | string[], requestId?}` →
`clear_agent_attention_response {requestId, agentId, agents}` (the updated snapshots). The
workspace turns `done` once none of its agents needs attention. pazedo clears an agent when its
tab renders in the active window (`PaseoAgentItem::render`), and opening a workspace from the
sidebar shows the agent that most recently finished unseen. Not used yet:
`workspace.clear_attention.request {workspaceId}` (Paseo's "Mark as read") and
`workspace.mark_unread.request {workspaceId}`.

Turn ends (verified 2026-11-21, test daemon, mock provider): an interrupting message
(`send_agent_message` with `activeTurnBehavior: interrupt`) produces `turn_canceled` for the
running turn and `turn_started` for the next in the same instant, both live with `seq: null`. The
daemon forwards a terminal event even when it is stale (its `turnId` is no longer the active
turn; `applyActiveTurnTerminal` in `agent-manager.ts`). From Paseo's source, not verified live:
Claude ends a turn (`result`) before a steered message starts its own, and starts an autonomous
turn when background work wakes it, so `turn_completed` is followed by `turn_started`.

Slash commands (verified 2026-11-21): `list_commands_request {agentId, draftConfig?}` →
`list_commands_response {agentId, commands: [{name, description, argumentHint, kind?:
command|skill}], error}`; names have no leading slash. A `user_message` timeline item carries the
sender's id as `clientMessageId` (in 0.15.4 too), and usually the same value as `messageId`; the
echo of a command the provider answers out of band (no turn) has only `clientMessageId`.

Background work (0.16, verified 2026-11-21 on the 0.16.2 test daemon): features
`agentBackgroundWork` and `agentBackgroundWorkStop`. `session.events.set_subscription.request`
accepts `agent.background_work.update` (`{subscriptionId?, agentId, items}`, the whole list).
`agent.background_work.list.request {agentId}` → `{agentId, items, error}`; for a mock agent the
error is "Background work inventory is unavailable". Items are `{id, kind, description|null,
command?, startedAt, canStop?, stopToken?}`. `agent.background_work.stop.request {agentId, itemId,
stopToken}` → `{agentId, itemId, error}`; an unknown item gives "Background work cannot be
stopped".

## Agent timeline

- `fetch_agent_timeline_request {agentId, direction: tail|before|after, cursor?: {epoch, seq},
  limit, projection: projected, wholeTurns}` returns merged history entries
  `{item, seqStart, seqEnd, timestamp, turnId}`, plus `epoch`, cursors, `hasOlder`/`hasNewer`,
  `reset`, `gap`. Verified: a mock agent's tail returned 23 entries of types `user_message`,
  `assistant_message`, `reasoning` and `tool_call`.
- `agent.timeline.set_subscription.request {agentIds}` starts live `agent_stream` pushes
  `{agentId, event, timestamp, seq?, epoch?}`. Verified: after `paseo-test send`, one
  `turn_started`, 176 token-level `timeline` events with consecutive `seq` (177 to 352), and
  `turn_completed`. Turn events carry no `seq`.
- Paseo's app subscribes, fetches the tail, applies live rows by `seq`, and fetches `after` the
  last cursor on a gap or after reconnect; a new `epoch`, `reset`, or
  `agent.timeline.replacement` means rebuilding from the tail.

### Timeline items and stream events

History entries and live `timeline` events carry an `AgentTimelineItemPayload`:
`user_message`, `assistant_message`, `reasoning`, `tool_call` (`callId`, `name`, `status`
running/completed/failed/canceled, and a `detail` of type shell, read, edit (with
`unifiedDiff`), write, search, fetch, sub_agent, plain_text, plan or unknown), `todo`, `error`,
`notification`, `compaction` and `plugin`. Live `assistant_message` events are deltas: each
holds the next chunk of text (verified; history entries are merged). Other stream events:
`thread_started`, `turn_started`, `turn_completed`, `turn_failed`, `turn_canceled`,
`permission_requested`, `permission_resolved`, `attention_required`. Typed in `protocol.rs` as
`TimelineItem`, `ToolCallDetail` and `AgentStreamEvent`, with an `Other` fallback.

### Creating agents and answering permissions (verified 2026-11-14)

- `agent.create.request {config: {provider, cwd, model?, modeId?, title?}, workspaceId?,
  initialPrompt?}` returns `agent.create.response {agent, error}`.
- A permission request raised before a client subscribed to the timeline is not replayed as a
  stream event; it is in the agent snapshot's `pendingPermissions`. A session view must read
  pending permissions from the snapshot when it opens.
- `agent_permission_response {agentId, requestId, response: {behavior: allow|deny,
  selectedActionId?}}` has no response message; `requestId` is the permission request's own id.
  The daemon then pushes `permission_resolved {requestId, resolution}` on the timeline and the
  turn continues (`turn_completed` for the mock plan approval).
- A `question` request (Claude's AskUserQuestion, Paseo's mock "emit synthetic questions")
  holds `input.questions: [{question, header, options: [{label, description?, preview?}],
  multiSelect, allowOther?, allowEmpty?, placeholder?}]`. The daemon sets `allowOther` on every
  Claude question, for a typed answer. Paseo's app answers with `{behavior: allow, updatedInput:
  {...input, answers: {<header>: <answer>}}}`: the chosen labels joined with ", ", or the typed
  text (replacing a single choice, appended to multiple ones). The Claude provider rekeys answers
  to the full question text and rejects an allow without a non-empty answer, leaving the request
  pending. Dismiss is `{behavior: deny, message: "Dismissed by user"}`. From the 0.16 app
  bundle and Paseo's `question-form-card-core.ts`; the response shape was verified 2026-11-22 on
  the 0.16.2 test daemon (its `permission_resolved` echoes the resolution).
- While a permission is pending the agent's `status` stays `running` with
  `requiresAttention: false`; the pending permission itself is the signal.

### Ordering and identity details that matter to a client (verified 2026-11-14)

- Request ids must be unique beyond one process. The daemon deduplicates `agent.create.request`
  by client id and request id; a client whose ids restart at zero after a restart gets
  `agent_request_key_conflict`. `paseo_client` prefixes ids with a random per-client value.
- A message sent with `send_agent_message_request {messageId}` comes back on the timeline as a
  `user_message` with `messageId` and `clientMessageId` equal to that id, both in history and
  in the live event. The live event can arrive before the send's response.
- `turn_completed` can arrive before `permission_resolved` for the same turn.

### Providers, models and modes (verified 2026-11-14)

- `get_providers_snapshot_request {cwd?}` returns `entries: [{provider, status
  (ready|loading|error|unavailable), enabled, label, models: [{id, label, isDefault,
  isSelectable?, ...}], modes: [{id, label}], defaultModeId}]`. Providers report `loading`
  until they have probed their models. A client that advertises `all_providers` also gets the
  dev-only `mock` provider on a dev daemon; one that does not (like a bare probe) does not.
- An agent snapshot carries `model`, `currentModeId` and `availableModes`.
- `create_agent_request` without `config.modeId` does not use the provider's `defaultModeId`:
  Claude reports `defaultModeId: "auto"` (both daemons, `paseo provider ls`, 2026-11-30), yet
  agents Pazedo created without a mode started in Always Ask (reported by the user). Pazedo
  sends the provider's `defaultModeId`, as Paseo's app evidently does.
- `set_agent_model_request {agentId, modelId}` and `set_agent_mode_request {agentId, modeId}`
  answer with `{agentId, accepted, error}`.
- `fetch_agent_timeline_request.limit` counts timeline rows, not projected entries: a limit of
  200 returned about 20 merged entries for a mock agent. Paseo's app pages 40 rows at a time.

### Messages between agents (verified 2026-11-14, real daemon)

When an agent starts another agent (`paseo run` from an agent's shell, or an orchestration tool), the new agent's
prompt is not a `user_message`: it is a `tool_call` named `agent_message`, `callId`
`paseo-agent-message:<uuid>`, with `agentMessage {event: message, sender: {id, serverId?,
title?}, text}` and a `plain_text` detail holding the same text. Other `event`s (`finished`,
`errored`, `permission-required`, `closed`) are news a parent receives about an agent it
started. pazedo shows `message` as a user message headed "From agent “<sender title>”" and the
others as cards titled after the event. Note also that `paseo run` called from inside an agent
defaults to that agent's workspace; pass `--cwd` and `--new-workspace local` to start elsewhere.

### Scripted mock prompts

The `mock` provider (test daemon only) reacts to phrases in the prompt, which makes session UI
testable without real accounts: "emit a synthetic plan approval" (a `plan` permission request
with actions `implement`/allow and `dismiss`/deny; verified), "emit synthetic questions", "emit a
synthetic turn failure", "replay a claude-shaped foreground shell tool call", "emit N agent
stream updates", "emit N byte diff agent stream payload". Any other prompt streams a synthetic
turn with text, reasoning and tool calls for the model's duration (`ten-second-stream`,
`one-minute-stream`, ...). Read from the 0.15.4 bundle; only the plan approval was tried.

## Terminals (verified 2026-11-14 unless noted)

- Terminals belong to a workspace. `create_terminal_request {cwd, workspaceId?, name?, size?}`
  returns `{terminal, error}`; without `workspaceId` the daemon picks a workspace of that
  directory. `subscribe_terminals_request {cwd, workspaceId}` lists only that workspace's
  terminals and answers with `terminals_changed` (with a `subscriptionId`); later
  `terminals_changed` pushes carry the **full** list again. `cwd` is required in 0.15.4 and
  optional since 0.16.
- `subscribe_terminal_request {terminalId, restore: {mode: live|visible-snapshot|full-snapshot,
  scrollbackLines?, size?}}` returns `{terminalId, slot, subscriptionId, error}`. Slots are
  per connection and were not reused between attaches (0, then 1).
- Binary frames `[opcode, slot, payload]`: Output 0x01 (raw PTY bytes), Input 0x02 (client to
  daemon, raw bytes), Resize 0x03 (JSON `{rows, cols, intent?: claim|update}`), Snapshot 0x04
  (JSON grid state; not observed), Restore 0x05, ReplayBegin/Data/End 0x06-0x08 (only for
  clients advertising `terminal_chunked_replay`; ReplayBegin carries `{rows, cols,
  retainedHistoryLines}`). A client without that capability gets one Restore frame right
  after the subscribe response: ANSI from xterm's serializer that rebuilds screen and
  scrollback (observed: the prompt, earlier commands and their output, then cursor position).
- Size ownership: `intent: "claim"` makes the sender the size owner, `"update"` is applied
  only from the owner; a missing intent counts as `claim` (compat). Read from the 0.15.4
  bundle; that our resize reached the PTY was verified through `$COLUMNS`.
- JSON alternative for input: `terminal_input {terminalId, message: {type: input, data} |
  {type: resize, rows, cols, intent?}}`.
- `unsubscribe_terminal_request {terminalId}` detaches. `terminal_stream_exit {subscriptionId?,
  terminalId, error?}` ends a stream: without `error` the process exited (verified with
  `exit`); with `error` the daemon lost track of it and the process may still run.

## Importing provider sessions (verified 2026-12-05, test daemon, Paseo 0.18.1)

- `fetch_recent_provider_sessions_request {cwd?, providers?, since?, limit? (≤200), query?}` →
  `{entries: [{providerId, providerLabel, providerHandleId, cwd, title, firstPromptPreview,
  lastPromptPreview, lastActivityAt}], filteredAlreadyImportedCount?, providerErrors?:
  [{provider, message}]}`. Sessions of archived agents are listed again.
- `import_agent_request {providerId, providerHandleId, cwd, workspaceId?, labels?}` is answered
  with a `status` message: `agent_resumed {agentId, timelineSize, agent}` or
  `agent_create_failed {error}`. The daemon does not check that the session exists: a made-up
  Claude session id imported an agent with an empty timeline.

## Workspaces from pull requests (2026-12-05, Paseo 0.18.1)

- `forge.search.request {cwd, query, limit?, kinds?}` → `forge.search.response {items, authState?,
  error}`. Items are `{kind: issue|change_request, forge?, number, title, url, state, body,
  labels, projectPath?, baseRefName?, headRefName?, updatedAt?}`; Pazedo asks for `kinds:
  ["change_request"]` with an empty query. Both daemons on this Mac answered `items: []` with
  `authState: "unauthenticated"`: the daemon searches with the machine's `gh`, which is not
  signed in here. The item shape is from the Zod schema only, not seen live.
- A worktree workspace checks out a pull request with `source: {kind: worktree, cwd, action:
  checkout, checkoutSource: {kind: change_request, forge?, number, projectPath?}}` (no
  `refName`). The daemon only checks out GitHub change requests (`forge` other than `github`
  fails). Sent to the test daemon for a repository without GitHub, it was accepted and failed
  in the checkout ("GitHub CLI authentication failed", creation phase `failed`), leaving no
  workspace.

## Projects, workspaces and closed agents (verified 2026-11-14, test daemon)

- `project.add.request {cwd}` adds a folder as a project (git or not) without a workspace:
  `project.add.response {project, error, errorCode?}`. pazedo's sidebar **+** uses it.
- `workspace.create.request {source, title?, ...}` always creates a new workspace (unlike
  `open_project_request`, which looks one up by directory). `source` is `{kind: directory,
  path, projectId?}` for the project's checkout, or `{kind: worktree, cwd, projectId?, action:
  branch-off|checkout, refName?, branchName?, ...}` for a new git worktree. With `branch-off`
  and no `branchName` the daemon picks a name (e.g. `black-piranha`) for both the worktree
  directory (`<paseo home>/worktrees/<hash>/<name>`) and its branch, off `refName`. Answered by
  `workspace.create.response {workspace, setupTerminalId, error, creation, ...}`. An optional
  `agent` / `firstAgentContext` starts an agent too (Paseo's app does; pazedo does not yet).
- `archive_workspace_request {workspaceId}` → `archive_workspace_response {workspaceId,
  archivedAt, error}` (the client also reads `canceled`, set when an undo from another client
  stopped it). Archives the workspace's agents, kills its terminals and, for a Paseo worktree no
  other workspace uses, deletes the worktree directory. The daemon sets `archivingAt` on the
  workspace while it runs, then removes it from the list. pazedo asks for confirmation (naming
  the worktree it deletes) and hides the row at once (verified 2026-11-15, test daemon).
- A workspace's `githubRuntime.pullRequest` carries, besides number, title, URL, state, merged
  and draft: `checksStatus` (none|pending|success|failure), `checks` [{name, status:
  success|failure|pending|skipped|cancelled, url, workflow, duration}], `reviewDecision`
  (approved|changes_requested|pending|null), `mergeable` (MERGEABLE|CONFLICTING|UNKNOWN),
  `baseRefName`/`headRefName`, `repoOwner`/`repoName`, and `forgeSpecific` (merge state, allowed
  merge methods, auto-merge and merge queue). pazedo shows the number and CI state in the row
  and the rest on hover.
- `branch_suggestions_request {cwd, query?, limit?}` lists branches, most recently committed
  first: `{branches, branchDetails?, error}`.
- `directory_suggestions_request {query, cwd?, includeFiles?, includeDirectories?, matchMode?:
  fuzzy|suffix, limit? (1-100)}` lists paths on the daemon's machine: `{directories, entries:
  [{path, kind}], error}`. An absolute prefix (`/root/dev/`, `~` expanded) lists what is under
  it; a bare name matches fuzzily under the home directory; an empty query returns nothing
  (verified 2026-11-15, dev box). pazedo's Add Project uses it for a daemon on another machine.
- `project.remove.request {projectId}` → `project.remove.response {projectId, accepted,
  removedWorkspaceIds, error}` (feature `projectRemove`). The daemon archives each of the
  project's workspaces (their agents and terminals, as `archive_workspace_request` does, but it
  does not delete worktrees) and then forgets the project; nothing on disk changes (read from
  Paseo's source, verified 2026-11-16, test daemon). It can take a while, so pazedo waits up to
  two minutes rather than its usual 30 seconds.
- `workspace.github.search_repositories.request {query, limit? (1-50)}` → `{status:
  success|unavailable|unauthenticated|error, repositories: [{id, name, nameWithOwner,
  description, visibility, updatedAt, cloneUrl}], available, error}` (feature
  `workspaceGithubRepositorySearch`). Runs `gh` on the daemon's machine: `gh repo list` for an
  empty query, `gh search repos` otherwise; `cloneUrl` follows `gh`'s configured git protocol.
  Without `gh` the status is `unavailable` with "GitHub CLI (gh) is not installed or not in
  PATH" (verified 2026-11-16, test daemon).
- `project.github.clone.request {repo, cloneProtocol?: https|ssh, targetDirectory}` →
  `project.github.clone.response {repo, checkoutPath, project, error}` (feature
  `projectGithubClone`). `repo` is a clone URL, or `owner/name` with `cloneProtocol`. The daemon
  clones into a temporary `.paseo-clone-*` folder in `targetDirectory` (created if missing),
  renames it to the repository's name, and adds it as a project; an existing checkout path is an
  error, and a failed clone leaves nothing behind. `git clone` gets five minutes, so pazedo waits
  five and a half (verified 2026-11-16, test daemon).
- `workspace.title.set.request {workspaceId, title}` renames a workspace; `null` or `""`
  reverts to the derived name: `workspace.title.set.response {requestId, workspaceId,
  accepted, title, error}`. Afterwards the workspace's `name` is the title and `title` mirrors
  it (verified 2026-11-15). pazedo renames inline from the sidebar (the row's pencil or its
  right-click menu); like Paseo's app, an empty name changes nothing.
- Agents whose provider session ended (status `closed`, e.g. after a daemon restart) are
  resumed by the daemon when a client opens them (they turned `idle` as soon as pazedo
  subscribed to their timeline). `refresh_agent_request {agentId}` resumes one explicitly; it
  is answered by a `status` message `{status: agent_refreshed, agentId, timelineSize}`. Paseo's
  app offers it as "Reload agent". Mock agents that never received a prompt have no history
  either way.

## Worktree setup (verified 2026-12-14, test daemon, Paseo 0.19.2; again 2026-12-15 on 0.21.4)

- A project's `paseo.json` lists `worktree.setup` commands, read from the new worktree, so
  from the branch it starts from. The daemon runs them in the background after
  `workspace.create.response`.
- A workspace's `setupStatus` is `running|completed|failed|blocked` or null (no setup, or none
  run since the daemon started: the status lives in the daemon's memory). Running is reported
  once the first command starts. Each change comes as a `workspace_update` upsert; seen live:
  null, `running`, `running`, `completed` (or `failed` for a command exiting 1). `blocked` is
  a pull request from another repository (`untrustedSource`), until
  `workspace.setup.run.request` allows it.
- `workspace.setup.subscribe.request {workspaceId}` → `workspace.setup.subscribe.response
  {subscriptionId, workspaceId, snapshot}`, then `workspace_setup_progress {subscriptionId,
  workspaceId, status, detail: {worktreePath, branchName, log, commands: [{index, command, cwd,
  log, status: running|completed|failed, exitCode, durationMs}], truncated?}, error,
  blockedSource?}` on every change until `subscription.release.request`. The daemon refuses it
  unless the client's hello has the `workspace_setup_observation` capability (which also stops
  the old delivery of every workspace's progress to every client) and owned subscriptions; the
  daemon announces it as the feature `workspaceSetupObservation`. Commands appear only once
  they start (the number of commands is not sent), and `durationMs` only once one finished.
  Pazedo also sends `workspace_setup_blocked`, without which a blocked setup is reported as
  failed. Seen live: a snapshot with the first command `completed` and `sleep 25` `running`,
  then `completed` or `failed` with `exitCode` 1.
- `workspace.setup.run.request {workspaceId}` → `{workspaceId, started, error}` clears a
  workspace's block and runs its setup; it does nothing for a setup that failed (from Paseo's
  source). `workspace_setup_status_request` fetches one snapshot.

## Images in agent messages (verified 2026-11-16)

Providers' images (e.g. a tool result's screenshot) arrive as an `assistant_message` of their
own: `\n\n![Image](file:///<tmp>/paseo-attachments-<random>/<sha256>.<ext>)\n\n`, a file the
daemon wrote on its machine (path segments percent-encoded, `)` escaped). The Paseo app reads it
with `file_explorer_request {cwd, path, mode: "file"}`; `path` is relative to `cwd`, so the
request names the file's folder and file name. Without `acceptBinary` the response carries
`file: {kind: "image", encoding: "base64", content, mimeType, size}`. Verified against the real
daemon with a 347 KB PNG. The mock provider emits such a message for the prompt "emit settled
assistant image markdown: ![alt](url)".

## Usage (verified 2026-11-16, both daemons, Paseo 0.15.4)

`usage.list_reports.request {requestId, forceRefresh?, reportIds?, agentId?}` (feature
`usageSources`) is answered by one `usage.list_reports.update {requestId, report}` per account,
then `usage.list_reports.response {requestId, error}`. A report entry has `id`, `sourceId`
(`claude`, `codex`, `opencode-go`, `copilot`, …), `sourceLabel`, `account.label` (the email),
`fetchedAt`, `icon` (SVG markup, not a name), `report` and, while it fails, `lastSuccessful`.
`report.status` is `available` (`planLabel`, `windows`, `balances`, `details`), `unavailable`
(`problem.kind`: `expired`, `rejected`, `no_quota`) or `error`. A window has `label` ("Session"),
`shortLabel` ("5h"; empty shows the percent alone), `summary` (shown in the compact summary),
`usedPct`, `remainingPct`, `resetsAt` and `tone` (`default`, `ok`, `warning`, `danger`). The daemon
caches each report for five minutes; the Paseo app reads every five minutes while visible and
shows the percent left. The older `provider.usage.list.request` (feature `providerUsageList`,
marked for removal after 2027-03-26) answers the same in one response. The daemon config's
`usage.enabled` turns the feature off. Accounts without summary windows (seen: OpenCode Go, GitHub Copilot) report balances or
details only. A test daemon on the same machine reports the same accounts as the real one.

`Client::request_with_updates` sends a `StreamingRequest` and collects its updates: an update
with the request's `requestId` and the request's `UPDATE_TYPE` goes to the request rather than
resolving it, so messages pushed in between still arrive as events.

## Observations and open questions

- Each `paseo run` from the CLI created a **new** workspace for the same directory
  (`wks_...` per run, all `local_checkout` of `~/dev/pazedo-sandbox`). The sidebar must expect
  several workspaces per directory.
- A first `fetch_agents_request` right after creating mock agents returned no entries; later
  ones listed them (by then `closed` with attention `finished`). Not explained yet.
- Capabilities pazedo advertises: `hello_rejection`, `owned_subscriptions`,
  `explicit_event_subscriptions`, `project_updates`, `all_providers`, `binary_chunking_v1`,
  `selective_agent_timeline`. Paseo's app sends more (timeline formats, terminal snapshot
  reflow, subagents, ...). Add them only when pazedo handles the format they enable.
