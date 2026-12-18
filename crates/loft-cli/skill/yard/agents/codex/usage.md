# Codex usage and reporting limits

During an identified native turn, the worker tries to observe
latest-request usage from an already running local Codex app server over its Unix-domain
WebSocket. It uses `$CODEX_HOME/app-server-control/app-server-control.sock`, or the same path
under `~/.codex`. The person selects another local socket by giving
`loft yard codex watch --app-server-socket ABSOLUTE_PATH` in the plugin's hooks; never change
hooks yourself to select one. It starts no Codex process and changes no configuration, collaboration mode or
permissions. The prompt hook waits at most 500 milliseconds for readiness.

Yard uses one source per turn for each caller. The first valid request report selects
the socket or the hook. A socket can subscribe without reporting usage, as can happen in T3.
A completed `PostModelRequest` with valid usage and a `request_id` can still select the hook.
Repeated IDs count once. On versions without IDs, only the socket supplies counts.
Gaps leave usage unavailable or partial, and reconnecting imports no historical token totals.
After a plugin update, direct the person to review changed hooks in Codex `/hooks`, approve
only the ones they trust and start a fresh session. Leave disabled hooks alone. Hook usage
does not enable decision notifications.

Fresh input excludes cached input, cached input is cacheRead, and output already includes
reasoning output. An absent cache-write counter stays unavailable. Zero cache writes from ChatGPT or unclassified
sources are unavailable. Verified API-key zeros and positive reported counts remain measured.
Raw source values are preserved in machine events and accounting checkpoints. Historical Codex
zeros without verified provenance are unavailable on the page; their source files are unchanged.
Native activity and
heartbeats continue without the usage source, and an unreported tool outcome stays unknown.
During concurrent subagent work, activity without a reliable agent identity is omitted.
The adapter does not parse transcripts. Its heartbeat worker has a 24-hour lifetime;
later hooked activity restarts a worker that ended. The integration supports local Codex
workflows; cloud orchestration does not run these plugin hooks.
