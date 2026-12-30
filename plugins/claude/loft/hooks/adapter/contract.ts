// The Claude adapter's normalized identity and coverage. Protocol one receives its original
// arguments and events; protocol two also receives this explicit report of native integration;
// protocol three also hears that the adapter classifies what each tool call consults; protocol
// four's `loft yard serve` takes `--listen` and `--join`; protocol five's page server runs on its
// own; protocol six's `loft yard assembly start` starts an Assembly; protocol seven brings
// `loft yard flush`.

export const HOST = 'claude-code'

/** The yard protocol from which the page server hears what each tool call consults. */
export const CONSULTS = 3

/** The yard protocol from which `loft yard serve` takes `--listen` and `--join`, which an earlier one refuses. */
export const LISTENS = 4
/** The first protocol with an independent server and verified adapter posts. */
export const INDEPENDENT = 5
/**
 * The version of the Claude observation format the mod writes, which `loft yard protocol` names as
 * `claudeObservations` where `loft yard claude hook --observations` translates it: from then on the
 * mod sends what it observes, and `loft` makes Yard's events of it.
 */
export const OBSERVATIONS = 1

/** The yard protocol from which `loft yard assembly start` starts an Assembly, which an earlier `loft` does not have. */
export const ASSEMBLES = 6

/**
 * The actions of `loft yard assembly` that the yard protocols 6 and 7 bring, which a `loft` runs
 * where its `loft yard protocol` lists no `assemblyActions`: a `loft` that runs more lists them.
 */
export const PROTOCOL_ACTIONS: readonly string[] = ['start', 'back', 'pause', 'resume', 'pr']

/** The yard protocol from which `loft yard flush` exists, which the mod runs in the background. */
export const FLUSHES = 7

export function descriptor(version: string, protocol: number) {
  return {
    format: 'yard-adapter/1',
    version,
    capabilities: {
      events: ['turn.start', 'turn.end', 'request', 'tool.start', 'tool.end', 'subagent.start', 'subagent.end', 'compaction', 'plan.start', 'plan.end'],
      nativeQuestions: true,
      nativePlans: true,
      taskMirroring: true,
      usage: ['input', 'cacheRead', 'cacheWrite', 'output'],
      ...(protocol >= CONSULTS ? { consults: true } : {}),
    },
  }
}
