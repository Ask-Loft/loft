// One session of a Copilot runtime through the SDK of the application that uses it, as session.py asks:
// the runtime beside the SDK, or the one CONTRACT_RUNTIME names. It runs in a project the person trusts,
// with no account and with a model on the loopback interface, and allows the calls the model is scripted
// to make and nothing else.

import { realpathSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";

const { CONTRACT_SDK, CONTRACT_RUNTIME, CONTRACT_MODEL, CONTRACT_PROMPT, CONTRACT_CALLS } = process.env;
const inputs = JSON.parse(CONTRACT_CALLS).map(([, input]) => input);
const { CopilotClient } = await import(`${CONTRACT_SDK}/copilot-sdk/index.js`);

// The model fills in its session and the submission it was given: see `filled` in session.py.
const scripted = (command, session) => {
  const unfilled = command
    .replaceAll(`--session=${session}`, "--session={SESSION}")
    .replace(/--submission [\w-]+/g, "--submission {KEY}");
  return inputs.some((input) => input.command === unfilled);
};
const place = (path) => join(realpathSync(dirname(resolve(path))), basename(path));
const named = (file) => inputs.some(({ path }) => path && place(path) === place(file));
const allowed = ({ kind, fullCommandText, fileName }, session) =>
  (kind === "shell" && scripted(fullCommandText, session)) || (kind === "write" && named(fileName));

const client = new CopilotClient({
  runtime: { kind: "spawned-stdio", ...(CONTRACT_RUNTIME && { path: CONTRACT_RUNTIME }) },
  mode: "coding-agent",
  github: { useLoggedInUser: false },
});
try {
  await client.start();
  const session = await client.createSession({
    model: "fixture/fixture",
    inference: {
      providers: [
        { name: "fixture", type: "openai", baseUrl: CONTRACT_MODEL, wireApi: "completions" },
      ],
      models: [{ provider: "fixture", id: "fixture" }],
    },
    permissions: {
      onRequest: (request, { sessionId }) => ({
        kind: allowed(request, sessionId) ? "approved" : "denied-by-rules",
      }),
    },
    workingDirectory: process.cwd(),
    enableConfigDiscovery: true,
    filesystem: { trustWorkingDirectory: "session" },
    hooks: { enableRepositoryHooks: true, enableHostHooks: true },
  });
  await session.sendAndWait(CONTRACT_PROMPT, 30000);
  await session.disconnect();
} finally {
  await client.stop();
}
