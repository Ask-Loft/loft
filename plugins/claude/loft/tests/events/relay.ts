// The relay of observations beneath the mod's outbox, answered from memory: what `loft yard claude
// hook --observations` prints for each batch, and what Claude Code does where it runs nothing: it
// refuses to run the command at all, cannot start it, or stops it once its time is up.

import { flush, keep, outboxOf, type Outbox } from '../../hooks/adapter/outbox'

export type Observation = Record<string, unknown> & { id: string; kind: string }
type Answer = 'taken' | 'undelivered' | 'lost' | 'unrunnable'

const SCHEMA = 'loft-yard-claude-hook/3'
export const refused = (errors: object[]) => ({ exitCode: 1, stderr: '', stdout: JSON.stringify({ schema: SCHEMA, outcome: 'error', errors }) })
const POSTED = { exitCode: 0, stderr: '', stdout: JSON.stringify({ schema: SCHEMA, outcome: 'posted', answer: {}, errors: [] }) }
const UNDELIVERED = { kind: 'claude-hook', message: 'The verified Yard server did not accept the post.', sites: [] }

/** What Claude Code rejects a mod's run with where its guard refuses the command's text. */
export const GUARDED = 'loft: $.process.run: a Claude Code settings file is not for plugins outside policy to write; read settings with $.settings.read'
const UNRUNNABLE = "loft: $.process.run(loft) failed to start: ENOENT: no such file or directory, posix_spawn 'loft'"

/**
 * A relay that names as invalid each observation whose agent has no type, and answers the rest in
 * turn. Claude Code refuses to run it with an observation whose turn `guards` holds, each time.
 * `stored` is what the mod keeps across sessions, which another process is given to go on with.
 */
export function relaying(answers: Answer[] = [], guards: ReadonlySet<string> = new Set(), stored = new Map<string, unknown>()) {
  const box: Outbox = outboxOf(7411)
  box.relay = { protocol: 5, words: ['loft'], port: 7411, listen: [], base: 'develop' }
  box.observations = 1
  /** The batches given to the relay, in order, those Claude Code refused to run it with included. */
  const runs: Observation[][] = []
  const taken: Observation[] = []
  /** Each beat the page server took through the relay. */
  const beats: Record<string, unknown>[] = []
  const world = {
    now: 0,
    isRunnable: true,
    /** Whether the page server takes a beat. */
    isHearing: true,
    /** What each batch waits on before the relay takes it. */
    taking: Promise.resolve(),
    session: 's1',
    toasts: [] as string[],
  }
  const $ = {
    session: { cwd: async () => '/work', id: async () => world.session },
    clock: { now: async () => world.now },
    ui: { toast: async (text: string) => void world.toasts.push(text) },
    store: {
      get: async (key: string) => structuredClone(stored.get(key)),
      set: async (key: string, value: unknown) => void stored.set(key, structuredClone(value)),
      delete: async (key: string) => void stored.delete(key),
    },
    process: {
      run: async (argv: string[], init: { stdin: string; timeoutMs: number }) => {
        if (argv.includes('/api/heard')) {
          if (!world.isHearing) return refused([UNDELIVERED])
          beats.push(JSON.parse(init.stdin) as Record<string, unknown>)
          return POSTED
        }
        await world.taking
        const { observations } = JSON.parse(init.stdin) as { observations: Observation[] }
        runs.push(observations)
        if (observations.some(observation => guards.has(String(observation.turn)))) throw new Error(GUARDED)
        if (!world.isRunnable) throw new Error(UNRUNNABLE)
        const errors = observations.flatMap((observation, place) => {
          if ((observation.agent as { type?: string } | undefined)?.type !== '') return []
          const path = `/observations/${place}`
          return [{ kind: 'claude-hook', message: `observations[${place}]: the agent's type is empty`, path, sites: [{ path }] }]
        })
        if (errors.length > 0) return refused(errors)
        // A batch of nothing reaches no page server.
        const answer = observations.length === 0 ? 'taken' : (answers.shift() ?? 'taken')
        if (answer === 'undelivered') return refused([UNDELIVERED])
        if (answer === 'unrunnable') throw new Error(UNRUNNABLE)
        if (answer === 'lost') {
          world.now += init.timeoutMs
          throw new Error(`loft: $.process.run(loft) aborted: still running after ${init.timeoutMs}ms`)
        }
        taken.push(...observations)
        return POSTED
      },
    },
  } as unknown as Parameters<typeof flush>[0]
  const common = { session: 's1', dir: '/work', at: '2026-01-01T10:00:07Z' }
  const good = (turn: string, kind = 'turn.start') => keep(box, { ...common, kind, turn })
  const bad = () => keep(box, { ...common, kind: 'subagent.start', agent: { id: 'a1', type: '' } })
  return { $, box, runs, taken, beats, good, bad, world, stored }
}

export const turns = (observations: readonly Record<string, unknown>[]) => observations.map(observation => observation.turn)
