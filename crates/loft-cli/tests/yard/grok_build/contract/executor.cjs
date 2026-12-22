// The hooks that Grok Build's Agents Window runs, by the executor of the installed application
// itself: node executor.cjs APPLICATION WORKSPACE HOME..., with the steps to run on standard input,
// a JSON list of {step, request}.
//
// A conversation of the Agents Window runs in a daemon, which makes this executor of the hooks
// files on disk. The daemon is read and never started: its text is compiled in memory up to the
// function past the executor's own, before anything that would run it, and the executor is asked
// for by name, once for each home. The homes and the workspace are the caller's, and other tools'
// hooks are loaded as the client loads them by default. The answer is the application's version and,
// for each home, the steps that have a hook, what each step's hooks ran and the reply the client
// makes of them.

const fs = require('node:fs')
const Module = require('node:module')
const path = require('node:path')

const [application, workspacePath, ...homes] = process.argv.slice(2)
const resources = path.join(application, 'Contents/Resources/app')
const daemon = path.join(
  resources,
  'extensions/cursor-agent-host/dist/agent-host-daemon/dist/bin/daemon.cjs',
)

/** The executor's constructor, out of the daemon's text. */
function constructor() {
  const text = fs.readFileSync(daemon, 'utf8')
  const end = text.indexOf('function createHeadlessHooksOverlay(')
  if (end < 0) throw new Error('the application has no executor of the hooks files on disk')
  const main = new Module(daemon)
  main.filename = daemon
  main.paths = Module._nodeModulePaths(path.dirname(daemon))
  const asked = 'init_create_headless_disk_hook_executor();module.exports=createHeadlessDiskHookExecutor;'
  main._compile(`${text.slice(0, end)};${asked}`, daemon)
  return main.exports
}

/** What the hooks of the home `homeDir` make of `steps`, by an executor of their own. */
async function run(create, homeDir, steps) {
  const runs = []
  const { hookExecutor } = create({
    homeDir,
    workspacePath,
    workspacePaths: [workspacePath],
    workspaceTrusted: true,
    enterpriseHooksPath: path.join(homeDir, 'no-enterprise-hooks.json'),
    onHookRun: ({ step, source, script, exitCode, stderr }) =>
      runs.push({ step, source, command: script.command, exitCode, stderr }),
  })
  await hookExecutor.whenConfigReady()
  const hooked = steps.map(({ step }) => step).filter((step) => hookExecutor.hasHooksForStep(step))
  const replies = []
  for (const { step, request } of steps) {
    const reply = (await hookExecutor.executeHookForStep(step, request)) ?? null
    replies.push({ step, call: request.tool_use_id, reply })
  }
  return { hooked, runs, replies }
}

async function main() {
  const steps = JSON.parse(fs.readFileSync(0, 'utf8'))
  const create = constructor()
  const made = []
  for (const home of homes) made.push(await run(create, home, steps))
  const { version } = JSON.parse(fs.readFileSync(path.join(resources, 'package.json'), 'utf8'))
  fs.writeSync(1, JSON.stringify({ version, made }))
}

main().then(
  () => process.exit(0),
  (error) => {
    console.error(error)
    process.exit(1)
  },
)
