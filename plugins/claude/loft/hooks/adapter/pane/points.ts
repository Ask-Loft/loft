// The points of an Assembly's intent as the pane shows them, in Markdown that each surface draws:
// the intent's own, by their numbers, with each aim's reason and what the work leaves out; and for
// a spec diff what its flag calls for, the size it measures beside the size the intent holds, and
// each point with the names of the nodes that meet it (the Feature "Keep the Yard page beside the
// session").

import type { PaneBlock, PaneFlag, PaneFlaggedPart, PaneView } from '../../../types'
import { records, textOf as text } from '../../model'

type Body = Record<string, unknown>

/** `words` on one line, so that a list item stays one. */
const line = (words: unknown) => text(words).replace(/\s*\n\s*/g, ' ')

/** Markdown's `items` under a heading `head`, where there are any. */
const listed = (head: string, items: string[]) => (items.length > 0 ? [`**${head}**`, items.join('\n')] : [])

/** An item, with each line of `beneath` within it. */
const item = (mark: string, words: string, beneath: string[]) => [`${mark} ${words}`, ...beneath.map(each => each && ' '.repeat(mark.length + 1) + each)].join('\n')

const because = (entry: Body) => (text(entry.because) ? ['', line(entry.because)] : [])

/** The points of the intent `body`, by their numbers, and what it leaves out. */
function ofIntent(body: Body): string[] {
  return [
    ...listed('What it takes', records(body.aims).map(aim => item(`${aim.number}.`, line(aim.aim), because(aim)))),
    ...listed('What stays', records(body.keeps).map(kept => item(`${kept.number}.`, line(kept.what), []))),
    ...listed('Left out', records(body.leavesOut).map(out => item('-', line(out.what), because(out)))),
  ]
}

/** The words of each point of the intent `view` holds, by its number. */
function pointsIn(view: PaneView): Map<unknown, string> {
  const intents = view.stages.flatMap(stage => stage.blocks).filter(block => block.version.body.gate === 'intent-agreed')
  const agreed = intents.findLast(block => block.outcome?.verdict === 'approved') ?? intents.at(-1)
  const body = agreed?.version.body ?? {}
  return new Map([...records(body.aims), ...records(body.keeps)].map(point => [point.number, line(point.aim ?? point.what)]))
}

/** Each point of the intent that the spec diff `body` answers, with the names of the nodes that meet it. */
function ofAnswer(body: Body, view: PaneView): string[] {
  const points = pointsIn(view)
  const answers = records(body.answers).map(met => {
    const keys = Array.isArray(met.metBy) ? met.metBy.map(text) : []
    const names = keys.map(key => `- ${line(view.names[key]) || `\`${key}\``}`)
    return item(`${met.to}.`, points.get(met.to) ?? `Point ${met.to}`, [...names, ...because(met)])
  })
  return [...listed('The intent, answered', answers), ...listed('Left open', records(body.open).map(open => item('-', line(open.what), because(open))))]
}

/** `n` things, named `one` or `many` as `n` asks. */
const counted = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`

/** The part a flag names, as the page names it: a sub-assembly's by its number and its name, where it has one, or the main's own. */
function whose({ subAssembly, name, main }: PaneFlaggedPart) {
  if (main) return "the main's own part"
  return name ? `${subAssembly}. ${line(name)}` : `sub-assembly ${subAssembly}`
}

/** What the flag `flag` calls for, in the page's words: a split, with the size the spec diff measures, or a change of the split, with each part that measures L or XL. */
function calledFor(flag: PaneFlag | null): string[] {
  if (flag === null) return []
  const words = flag.calls === 'split' ? `Measures ${flag.size}, which calls for a split` : `Its split calls for a change: ${flag.parts.map(part => `${whose(part)} measures ${part.size}`).join(', ')}`
  return [`**${words}.**`]
}

/**
 * For the approval of a spec diff, what its flag calls for, first, then the size it measures with the
 * figures it came from, beside the size the intent holds, as `loft yard read` gives them.
 */
function ofMeasure(body: Body, view: PaneView): string[] {
  const diff = view.specDiff
  if (body.gate !== 'spec-approved' || !diff) return []
  const { size, features, requirements, criteria, intentSize } = diff.measure
  const from = `${counted(features, 'Feature', 'Features')}, ${counted(requirements, 'Requirement', 'Requirements')} and ${counted(criteria, 'criterion', 'criteria')}`
  return [...calledFor(diff.flag), `Measures **${size}**, from ${from}${intentSize ? `; the intent holds ${intentSize}` : ''}.`]
}

/** What an approval shows after its Markdown, or in its place; empty where it holds no points. */
export function pointsOf(block: PaneBlock, view: PaneView): string {
  const { body } = block.version
  return [...ofIntent(body), ...ofMeasure(body, view), ...ofAnswer(body, view)].join('\n\n')
}
