# Codex usage and reporting limits

Native hooks carry no token counters. During an identified native turn, the worker observes
latest-request usage from an already running local Codex app server over its Unix-domain
WebSocket. It uses `$CODEX_HOME/app-server-control/app-server-control.sock`, or the same path
under `~/.codex`. The person selects another local socket by giving
`loft yard codex watch --app-server-socket ABSOLUTE_PATH` in the plugin's hooks; never change
hooks yourself to select one. It starts no Codex process and changes no configuration, collaboration mode or
permissions. The prompt hook waits at most 500 milliseconds for readiness; an absent server,
an unready new thread or an observation gap leaves usage unavailable or partial. It disconnects
when the turn ends, and reconnecting imports no historical token totals.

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
