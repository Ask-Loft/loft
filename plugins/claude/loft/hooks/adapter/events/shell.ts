// The names of the `loft` subcommands a shell command runs, for a tool call's event: `loft` by
// its name, by a path to it, or through a shell variable the command sets to either; never a word
// of quoted text or of a heredoc (the Feature "Record a session's events"). Pure.

/** `loft`'s own subcommands: a name is taken only from this list. */
export const LOFT_SUBCOMMANDS: readonly string[] = [
  'init',
  'fmt',
  'check',
  'import',
  'publish',
  'pull',
  'find',
  'terms',
  'reconcile',
  'verify',
  'status',
  'review',
  'merge-driver',
  'skill',
  'record-install',
  'remote',
  'interface',
  'telemetry',
  'update-check',
  'yard',
  'render',
]

/** A word of a shell command, and whether any of it was quoted. */
export type Word = { text: string; quoted: boolean }

const SEPARATORS = new Set([';', '&', '|', '\n'])

/** The command with every heredoc's body left out. */
function withoutHeredocs(command: string): string {
  const lines = command.split('\n')
  const kept: string[] = []
  let ending: string | null = null
  for (const line of lines) {
    if (ending !== null) {
      if (line.trim() === ending) ending = null
      continue
    }
    kept.push(line)
    // `<<<` is a here-string, which opens no heredoc.
    const opened = /(?<!<)<<(?!<)-?\s*(['"]?)([A-Za-z_][A-Za-z0-9_]*)\1/.exec(line)
    if (opened) ending = opened[2]!
  }
  return kept.join('\n')
}

/** The marks that a `\` before them makes part of a word; before any other it stands for itself. */
const ESCAPED = new Set(['\'', '"', ' ', ';', '&', '|', '(', ')', '#'])

/**
 * Where the quote that opens at `open` of `source` closes: at its end where nothing closes it.
 * Within double quotes, a `\` keeps the mark after it from closing them.
 */
function closingQuote(source: string, open: number): number {
  const quote = source[open]!
  let at = open + 1
  while (at < source.length && source[at] !== quote) at += quote === '"' && source[at] === '\\' ? 2 : 1
  return Math.min(at, source.length)
}

/**
 * The simple commands of a shell command, each as its words, with every heredoc's body and every
 * comment left out, and a line that ends in `\` gone on with in the next. A subshell's `(` and `)`
 * are each a command of their own word, so that a reader can tell where a subshell's `cd` ends; an
 * `&` within a redirection, as in `2>&1` or `&>`, stays in its word.
 */
export function commandsOf(command: string): Word[][] {
  const commands: Word[][] = [[]]
  let word = ''
  let quoted = false
  let isWord = false
  const end = () => {
    if (isWord) commands.at(-1)!.push({ text: word, quoted })
    word = ''
    quoted = false
    isWord = false
  }
  const source = withoutHeredocs(command)
  for (let i = 0; i < source.length; i++) {
    const c = source[i]!
    if (c === "'" || c === '"') {
      const close = closingQuote(source, i)
      const inner = source.slice(i + 1, close)
      word += inner
      quoted = quoted || !(c === '"' && VARIABLE.test(inner))
      isWord = true
      i = close
    } else if (c === '\\' && source[i + 1] === '\n') {
      i++
    } else if (c === '\\' && ESCAPED.has(source[i + 1] ?? '')) {
      word += source[++i]
      isWord = true
    } else if (c === '#' && !isWord) {
      const line = source.indexOf('\n', i)
      i = line === -1 ? source.length : line - 1
    } else if (c === ' ' || c === '\t') {
      end()
    } else if (c === '&' && ((isWord && /[<>]$/.test(word)) || source[i + 1] === '>')) {
      word += c
      isWord = true
    } else if (c === '(' || c === ')') {
      end()
      if (commands.at(-1)!.length > 0) commands.push([])
      commands.at(-1)!.push({ text: c, quoted: false })
      commands.push([])
    } else if (SEPARATORS.has(c)) {
      end()
      if (commands.at(-1)!.length > 0) commands.push([])
    } else {
      word += c
      isWord = true
    }
  }
  end()
  return commands.filter(words => words.length > 0)
}

const ASSIGNMENT = /^([A-Za-z_][A-Za-z0-9_]*)=(.*)$/s
const VARIABLE = /^\$(?:\{([A-Za-z_][A-Za-z0-9_]*)\}|([A-Za-z_][A-Za-z0-9_]*))$/

/** The number of words that open `words` by assigning shell variables. */
export function assignments(words: Word[]): number {
  let n = 0
  while (n < words.length && !words[n]!.quoted && ASSIGNMENT.test(words[n]!.text)) n++
  return n
}

const isLoft = (word: string) => word === 'loft' || /[\\/]loft(\.exe)?$/.test(word)

/** The words of the shell's own grammar that a command follows. */
const CONTROL = new Set(['!', '{', 'if', 'then', 'elif', 'else', 'while', 'until', 'do'])

/**
 * A program that runs the command its words end in: its options that take the next word as their value,
 * how many words of its own come before the command, and the options with which it runs none.
 */
type Wrapper = { valued?: string[]; own?: number; idle?: RegExp }

const TIMEOUT: Wrapper = { valued: ['-k', '--kill-after', '-s', '--signal'], own: 1 }
const WRAPPERS = new Map<string, Wrapper>([
  // With `-v` or `-V` it says what a name stands for.
  ['command', { idle: /^-[a-z]*v/i }],
  ['env', { valued: ['-u', '--unset', '-C', '--chdir', '-P'] }],
  ['exec', { valued: ['-a'] }],
  ['gtimeout', TIMEOUT],
  ['nice', { valued: ['-n', '--adjustment'] }],
  ['nohup', {}],
  ['time', { valued: ['-f', '--format', '-o', '--output'] }],
  ['timeout', TIMEOUT],
])

/**
 * Whether the next word is the value of `option`, given a program's options that take one. Of short
 * options written as one word, the first that takes a value takes the rest of the word, if there is any.
 */
function takesNext(option: string, valued: string[]): boolean {
  if (option.startsWith('--')) return valued.includes(option)
  const letters = [...option]
  return letters.findIndex((letter, place) => place > 0 && valued.includes(`-${letter}`)) === letters.length - 1
}

/** The command that `words` run in the end: past the shell's control words, its assignments and the programs that run another. */
export function commandWithin(words: Word[]): Word[] {
  let at = assignments(words)
  while (at < words.length && !words[at]!.quoted) {
    const { text } = words[at]!
    const wrapper = WRAPPERS.get(text.replace(/^.*\//, ''))
    if (wrapper === undefined && !CONTROL.has(text)) break
    at++
    while (wrapper !== undefined && words[at]?.text.startsWith('-')) {
      const option = words[at]!.text
      if (wrapper.idle?.test(option)) return []
      at += takesNext(option, wrapper.valued ?? []) ? 2 : 1
    }
    at += wrapper?.own ?? 0
    at += assignments(words.slice(at))
  }
  return words.slice(at)
}

/**
 * The words the shell command gives each `loft` it runs, those after the program, in the order they
 * run; where `within` finds the command another runs, as {@link commandWithin} does, those it runs so too.
 */
export function loftRuns(command: string, within: (words: Word[]) => Word[] = words => words): Word[][] {
  const variables = new Map<string, string>()
  const runs: Word[][] = []
  for (const words of commandsOf(command)) {
    const n = assignments(words)
    if (n === words.length) {
      for (const word of words) {
        const [, name, value] = ASSIGNMENT.exec(word.text)!
        variables.set(name!, value!)
      }
      continue
    }
    const [first, ...rest] = within(words.slice(n))
    if (first === undefined) continue
    const variable = VARIABLE.exec(first.text)
    const program = variable ? variables.get((variable[1] ?? variable[2])!) : first.quoted ? undefined : first.text
    if (program !== undefined && isLoft(program)) runs.push(rest)
  }
  return runs
}

/** The `loft` subcommands the shell command runs, each named once, in the order they run. */
export function loftSubcommands(command: string): string[] {
  const names = loftRuns(command).flatMap(words => {
    const sub = words.find(word => !word.text.startsWith('-'))
    return sub && !sub.quoted && LOFT_SUBCOMMANDS.includes(sub.text) ? [sub.text] : []
  })
  return [...new Set(names)]
}
