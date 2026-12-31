// How the mod runs `loft`: through the plugin's `loftCommand` setting, quietly, with
// `--format json`, reading the one JSON document the command prints and nothing else (the
// Feature "The Loft plugin").

import type { EngineInterface, PluginOptions } from 'claude-code'

import { commandWords, parseDocument } from './model'

/** A run is the mod's, not the person's: it sends no command event and asks for no update. */
export const QUIET = { LOFT_TELEMETRY: 'off', LOFT_UPDATE_CHECK: 'off' }

/** The page server's port unless the `yardPort` setting names another. */
export const DEFAULT_PORT = 7411

/**
 * The plugin's settings: the words that run loft, the base branch and the page server's port.
 * `notIp` holds each entry of `yardListen` that `loft yard serve --listen` refuses, which `listen`
 * leaves out, so that one typo does not keep the page server from starting. `protocol` and
 * `actions` are what `loft yard protocol` reported: the yard protocol, and the actions of `loft yard
 * assembly` that `yard_assembly` offers.
 */
export type Settings = {
  words: string[]
  base: string
  port: number
  listen: string[]
  notIp?: string[]
  wildcards?: string[]
  protocol?: number
  actions?: readonly string[]
}

function addressesOf(setting: unknown): string[] {
  return typeof setting === 'string' ? setting.split(/[\s,]+/).filter(address => address !== '') : []
}

function wildcard(text: string): boolean {
  if (text === '0.0.0.0') return true
  if (!text.includes(':') || !/^[0-9a-fA-F:.]+$/.test(text)) return false
  try {
    return ['[::]', '[::ffff:0:0]'].includes(new URL(`http://[${text}]/`).hostname)
  } catch {
    return false
  }
}

export function isListenAddress(text: string): boolean {
  if (wildcard(text)) return false
  if (/^\d{1,3}(\.\d{1,3}){3}$/.test(text)) {
    return text.split('.').every(part => Number(part) <= 255 && (part === '0' || !part.startsWith('0')))
  }
  if (!text.includes(':') || !/^[0-9a-fA-F:.]+$/.test(text)) return false
  try {
    return !['[::]', '[::ffff:0:0]'].includes(new URL(`http://[${text}]/`).hostname)
  } catch {
    return false
  }
}

export function settingsOf(options: PluginOptions): Settings {
  const command = typeof options.loftCommand === 'string' ? options.loftCommand : 'loft'
  const base =
    typeof options.baseBranch === 'string' && options.baseBranch.trim() !== '' ? options.baseBranch.trim() : 'develop'
  const port = Number(options.yardPort)
  const addresses = addressesOf(options.yardListen)
  return {
    words: commandWords(command),
    base,
    port: Number.isInteger(port) && port > 0 && port < 65536 ? port : DEFAULT_PORT,
    listen: addresses.filter(isListenAddress),
    notIp: addresses.filter(address => !wildcard(address) && !isListenAddress(address)),
    wildcards: addresses.filter(wildcard),
  }
}

/**
 * The commands to try for loft, in order: the words of the `loftCommand` setting; while they are
 * the bare `loft`, its default, then the `loft` that `cargo install` puts in the `bin` of cargo's
 * home, `cargoHome` where it is set and `home`'s `.cargo` otherwise, and `loft.exe` as Windows
 * names it.
 */
export function loftCandidates(words: readonly string[], home: string | undefined, cargoHome?: string): string[][] {
  const isBare = words.length === 1 && words[0] === 'loft'
  const cargo = cargoHome || (home ? `${home.replace(/[\\/]+$/, '')}/.cargo` : undefined)
  if (!isBare || !cargo) return [[...words]]
  const bin = `${cargo.replace(/[\\/]+$/, '')}/bin`
  return [[...words], [`${bin}/loft`], [`${bin}/loft.exe`]]
}

/** A JSON document a `loft` command printed. */
export type Doc = Record<string, unknown>

/**
 * What one run gave: its document where it printed one, its exit code, and why it never ran; the
 * bytes it printed on standard output, and whether Claude Code cut them short.
 */
export type Ran = { doc?: Doc; exitCode: number; stderr: string; unrun?: string; printed?: number; truncated?: boolean }

/** The number of bytes `text` takes in UTF-8. */
export function bytesOf(text: string): number {
  return new TextEncoder().encode(text).length
}

/**
 * The path of one of Claude Code's settings files, from its `.claude` directory on. Claude Code's
 * built-in guard runs no command of a mod's that names one, in an argument or on its standard input.
 * The mod keeps to it: it leaves the path out, and never writes it in a form the guard does not know.
 */
const SETTINGS_FILE = /\.claude[\\/]+(?:settings(?:\.local)?|cowork_settings|keybindings)\.json[\w.-]*/i

/** What stands in the place of a settings file's path: one word, which a shell reads as a path. */
const LEFT_OUT = 'left-out'

/** `text` with the path of each settings file left out; the directory that holds `.claude` stays. */
export function withoutSettings(text: string): string {
  return text.replace(new RegExp(SETTINGS_FILE, 'gi'), LEFT_OUT)
}

/** The first path of a settings file `text` names, if it names one. */
export function settingsFileIn(text: string): string | undefined {
  return SETTINGS_FILE.exec(text)?.[0]
}

/** The argument vector of `loft <args> --format json`. */
export function loftArgv(settings: Settings, args: readonly string[]): string[] {
  return [...settings.words, ...args, '--format', 'json']
}

/** Runs an argument vector of `loft` in `cwd`, quietly, and reads its document. */
export async function runLoft(
  $: EngineInterface,
  cwd: string,
  argv: string[],
  init: { stdin?: string; timeoutMs?: number } = {},
): Promise<Ran> {
  try {
    const ran = await $.process.run(argv, {
      cwd,
      env: QUIET,
      timeoutMs: init.timeoutMs ?? 30000,
      ...(init.stdin !== undefined ? { stdin: init.stdin } : {}),
    })
    // Output cut short is never a document, even where the bytes kept would read as one.
    const truncated = ran.isStdoutTruncated === true
    return {
      doc: truncated ? undefined : parseDocument(ran.stdout),
      exitCode: ran.exitCode,
      stderr: ran.stderr,
      printed: bytesOf(ran.stdout),
      truncated,
    }
  } catch (error) {
    return { exitCode: -1, stderr: '', unrun: error instanceof Error ? error.message : String(error) }
  }
}
