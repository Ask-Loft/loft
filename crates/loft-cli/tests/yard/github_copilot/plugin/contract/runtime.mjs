// One session of the Copilot runtime that Visual Studio Code bundles, through the SDK beside it, as
// session.py asks: in a project the person trusts, with no account and with a model on the loopback
// interface. It allows the commands the model is scripted to run and nothing else.

const { CONTRACT_SDK, CONTRACT_MODEL, CONTRACT_PROMPT, CONTRACT_COMMANDS } = process.env;
const commands = JSON.parse(CONTRACT_COMMANDS);
const { CopilotClient } = await import(`${CONTRACT_SDK}/copilot-sdk/index.js`);

const client = new CopilotClient({
  runtime: { kind: "spawned-stdio" },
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
      onRequest: ({ kind, fullCommandText }) => ({
        kind: kind === "shell" && commands.includes(fullCommandText) ? "approved" : "denied-by-rules",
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
