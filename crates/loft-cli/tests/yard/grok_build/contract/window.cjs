// The plugins that Grok Build's Agents Window loads from a home, by the loader of the installed
// application itself: node window.cjs APPLICATION HOME WORKSPACE THIRD_PARTY
//
// The application is read and never started. Its loader is a function inside a bundle, found by
// what it logs, since the bundle's own names change with each build, and reached from a copy of
// the bundle's text in memory. What the loader does not use is an empty stand-in: the editor's API,
// native modules and everything that reaches the network. THIRD_PARTY is `true` or `false`: what the client's "Include Third-Party Plugins,
// Skills, and Other Configs" setting gives the loader.

const fs = require('node:fs')
const Module = require('node:module')
const path = require('node:path')

const [application, home, workspace, thirdParty] = process.argv.slice(2)
const resources = path.join(application, 'Contents/Resources/app')
const bundle = path.join(resources, 'extensions/cursor-agent-exec/dist/main.js')

/** The bundle's text with its loader of plugins given to `globalThis.loadPlugins`. */
function reached(text) {
  const logged = text.indexOf('loadUserLocalPlugins: no home directory')
  const starts = [...text.slice(0, logged).matchAll(/async function ([\w$]+)\(e,t=\{\}\)\{/g)]
  const loader = starts.at(-1)
  if (logged < 0 || !loader) throw new Error('the application has no loader of local plugins')
  return `${text.slice(0, loader.index)}globalThis.loadPlugins=${loader[1]};${text.slice(loader.index)}`
}

/** Anything the bundle asks, as it loads, of what is not there. */
function anything() {
  return new Proxy(function () {}, {
    get: (target, key) => {
      if (key === 'prototype') return target.prototype
      if (key === Symbol.toPrimitive) return () => ''
      return key === 'then' ? undefined : anything()
    },
    apply: anything,
    construct: anything,
  })
}

const ABSENT = ['vscode', 'dgram', 'http', 'http2', 'https', 'net', 'tls']

const load = Module._load
Module._load = function (name, ...rest) {
  if (ABSENT.includes(name.replace(/^node:/, ''))) return anything()
  try {
    return load.call(this, name, ...rest)
  } catch (error) {
    if (['MODULE_NOT_FOUND', 'ERR_DLOPEN_DISABLED'].includes(error.code)) return anything()
    throw error
  }
}

async function main() {
  const main = new Module(bundle)
  main.filename = bundle
  main.paths = Module._nodeModulePaths(path.dirname(bundle))
  main._compile(reached(fs.readFileSync(bundle, 'utf8')), bundle)
  const said = []
  const loaded = await globalThis.loadPlugins([workspace], {
    userHomeDir: home,
    loadClaude: thirdParty === 'true',
    log: { log: (level, text) => said.push(`${level} ${text}`) },
  })
  const plugins = loaded.plugins.map(({ identifier, version, skills, hooks }) => ({
    name: identifier.sourceInfo.name,
    source: identifier.source,
    version,
    skills: skills.map((skill) => skill.path).sort(),
    hooks,
  }))
  const { version } = JSON.parse(fs.readFileSync(path.join(resources, 'package.json'), 'utf8'))
  fs.writeSync(1, JSON.stringify({ version, plugins, said }))
}

main().then(
  () => process.exit(0),
  (error) => {
    console.error(error)
    process.exit(1)
  },
)
