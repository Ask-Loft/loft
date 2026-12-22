// One turn as both sides of the Claude observation format are held to it: the observations the
// mod sends of it (`yard-observations.test.ts`), and the events `loft yard claude hook
// --observations` makes of them (loft's `tests/yard/claude/observations.rs`), which relays the
// batch through the shipped binary in a tree of its own in place of `tree`. Each observation
// leaves out its id, session, directory and time, which each side gives. Each event lists the
// fields it is held to. Keep it JSON.

export const TURN = /* observation-cases:start */ {
  "tree": "/work/shelf",
  "observations": [
    { "kind": "turn.start", "turn": "t1" },
    { "kind": "request", "turn": "t1", "model": "claude-test-1", "tools": ["Read"], "tokens": { "input": 10, "cacheRead": 100, "cacheWrite": 20, "output": 5 }, "hostVersion": "2.1.334", "provider": "bedrock" },
    { "kind": "tool.start", "tool": "Edit", "call": "u1", "input": { "file_path": "/work/shelf/spec/a.yaml" } },
    { "kind": "tool.end", "tool": "Edit", "call": "u1", "failed": false },
    { "kind": "tool.start", "tool": "Bash", "call": "u2", "input": { "command": "loft check" } },
    { "kind": "tool.end", "tool": "Bash", "call": "u2", "failed": false },
    { "kind": "tool.start", "tool": "Glob", "call": "u3", "input": { "path": "/work/shelf", "pattern": "spec/**/*.yaml" } },
    { "kind": "tool.end", "tool": "Glob", "call": "u3", "failed": true },
    { "kind": "tool.start", "tool": "Grep", "call": "u4", "input": { "path": "/work/shelf/spec" } },
    { "kind": "tool.end", "tool": "Grep", "call": "u4", "failed": false },
    { "kind": "subagent.start", "agent": { "id": "a9", "type": "Explore" }, "model": "claude-test-1" },
    { "kind": "turn.end", "turn": "a9-turn", "agent": { "id": "a9", "type": "Explore" } },
    { "kind": "subagent.end", "agent": { "id": "a9", "type": "Explore" } },
    { "kind": "turn.end", "turn": "t1", "tokens": { "input": 10, "cacheRead": 100, "cacheWrite": 20, "output": 5 } }
  ],
  "events": [
    { "kind": "turn.start", "turn": "t1" },
    { "kind": "request", "turn": "t1", "model": "claude-test-1", "tools": ["Read"], "tokens": { "input": 10, "cacheRead": 100, "cacheWrite": 20, "output": 5 }, "hostVersion": "2.1.334", "provider": "bedrock" },
    { "kind": "tool.start", "tool": "Edit", "call": "u1", "edits": ["spec"] },
    { "kind": "tool.end", "tool": "Edit", "call": "u1", "failed": false },
    { "kind": "tool.start", "tool": "Bash", "call": "u2", "loft": ["check"] },
    { "kind": "tool.end", "tool": "Bash", "call": "u2", "failed": false },
    { "kind": "tool.start", "tool": "Glob", "call": "u3", "reads": ["spec"] },
    { "kind": "tool.end", "tool": "Glob", "call": "u3", "failed": true },
    { "kind": "tool.start", "tool": "Grep", "call": "u4", "reads": ["spec"] },
    { "kind": "tool.end", "tool": "Grep", "call": "u4", "failed": false },
    { "kind": "subagent.start", "agent": { "id": "a9", "type": "Explore" }, "model": "claude-test-1" },
    { "kind": "turn.end", "turn": "a9-turn", "agent": { "id": "a9", "type": "Explore" } },
    { "kind": "subagent.end", "agent": { "id": "a9", "type": "Explore" } },
    { "kind": "turn.end", "turn": "t1", "tokens": { "input": 10, "cacheRead": 100, "cacheWrite": 20, "output": 5 } }
  ]
} /* observation-cases:end */
