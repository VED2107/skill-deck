import type { EngineInterface, Register } from 'claude-code'

// Files under %LOCALAPPDATA%/SkillDeck are the only channel between the app and a session:
//   sessions/<id>.json  written here: who and where this session is
//   queue/<id>.json     written by the app: the selection waiting for this session
//   state/<id>.json     written here: what was delivered and what Claude has really loaded
//   touched/<id>.json   written here: files Claude read or changed, for the codebase map
//   model/<id>.json     written by the app: the model to switch this session to
//   effort/<id>.json    written by the app: how hard Claude should think in this session
//   defaults.json       written by the app: selections for every new session, or for one project
//   codebase.json       written by the app: where Claude uses the codebase map by itself
//   activity/<id>.json  written here: what the map was asked and which files were used, never prompts or file contents
//   listing/<id>.json   written here: how many skill descriptions Claude sees in this session, and their size
//   context/<id>.json   written here: Claude Code's own figures for this session's context
// Only the model request is looked for on a timer, so that it works while Claude waits. The queue is read when the user submits a prompt and, while Claude is working, after each tool call.
type Skill = { id: string; name: string; path: string; native: boolean }
type Show = 'standard' | 'focused' | 'isolated'
type Selection = { token: string; scope: 'prompt' | 'session'; skills: Skill[]; focus?: string[]; show?: Show }
type Loaded = { id: string; how: 'skill' | 'file'; at: number }
type State = { token: string; scope: string; deliveredAt: number; skills: Skill[]; loaded: Loaded[]; focus?: string[]; show?: Show }

const norm = (p: string) => p.replaceAll('\\', '/').toLowerCase()

let dir = ''
let current = ''
let isFirstPrompt = true
let needsRepeat = false
let isTaking = false
/** The running turn of the main conversation, which Stop ends. */
let turn: string | undefined
let models: readonly string[] = []
const LEVELS = ['low', 'medium', 'high', 'xhigh', 'max'] as const
type Level = (typeof LEVELS)[number]
// `picked` is the level chosen in the app; `own` is what Claude Code itself would send, and for which model.
let picked: Level | undefined
let own: { effort?: Level | number; model: string } | undefined
let saving: Promise<void> = Promise.resolve()
let state: State | undefined
let touched: string[] = []

// ---- The codebase map: one `skill-deck --serve` process for this session, started when it is first needed ----

type Mode = 'off' | 'first' | 'strict'
type Reply = { id: number; text: string; files: string[]; symbols: number; considered: number; ms: number; tokens: number; state: 'ready' | 'updating' | 'indexing' | 'failed'; indexed: number; source: number; checked: number }
type Event = { at: number; kind: string; files?: string[]; query?: string; ms?: number; tokens?: number; symbols?: number; considered?: number; state?: string; root?: string; note?: string }
let server: { token: any; next: number; waiting: Map<number, (r: Reply | undefined) => void> } | undefined
let events: Event[] = []
let askedMap = false
let nudged = false

function stopServer($: EngineInterface) {
  const old = server
  server = undefined
  if (!old) return
  for (const done of old.waiting.values()) done(undefined)
  void $.process.close({ token: old.token }).catch(() => {})
}
async function startServer($: EngineInterface) {
  const { token } = await $.process.open({ argv: [`${dir}/skill-deck.exe`, '--serve'] })
  const mine = { token, next: 1, waiting: new Map<number, (r: Reply | undefined) => void>() }
  server = mine
  void (async () => {
    let rest = ''
    try {
      for (;;) {
        const piece = await $.process.read({ token })
        if ('exit' in piece) break
        if (piece.stream !== 'stdout' || !('text' in piece)) continue
        rest += piece.text
        for (let end = rest.indexOf('\n'); end >= 0; end = rest.indexOf('\n')) {
          const line = rest.slice(0, end)
          rest = rest.slice(end + 1)
          try {
            const reply = JSON.parse(line) as Reply
            mine.waiting.get(reply.id)?.(reply)
            mine.waiting.delete(reply.id)
          } catch {} // not a reply; the caller times out
        }
      }
    } catch {}
    if (server === mine) stopServer($)
  })()
  return mine
}
async function ask($: EngineInterface, what: Record<string, unknown> & { root: string }, wait: number): Promise<Reply | undefined> {
  try {
    const s = server ?? (await startServer($))
    const id = s.next++
    const answer = new Promise<Reply | undefined>(done => {
      s.waiting.set(id, done)
      $.clock.after(wait + 1500, () => { if (s.waiting.delete(id)) done(undefined) })
    })
    await $.process.send({ token: s.token, text: JSON.stringify({ id, wait, focus: state?.focus ?? [], touched: touched.slice(-60), ...what }) + '\n' })
    return await answer
  } catch {
    stopServer($)
    return undefined
  }
}

async function record($: EngineInterface, e: Omit<Event, 'at'>) {
  if (!current) return
  events = [...events, { at: await $.clock.now(), ...e }].slice(-600)
  await save($, `${dir}/activity/${current}.json`, events).catch(() => {}) // only the app's display depends on it
}

/** The project a file belongs to: the nearest folder with a repository. */
const projects = new Map<string, string>()
async function projectOf($: EngineInterface, file: string) {
  const start = file.replaceAll('\\', '/').split('/').slice(0, -1)
  const key = start.join('/')
  const known = projects.get(key)
  if (known !== undefined) return known
  let found = ''
  for (let n = start.length; n > 1 && !found; n--) {
    const at = start.slice(0, n).join('/')
    if (await $.fs.exists(`${at}/.git`).catch(() => false)) found = at
  }
  projects.set(key, found)
  return found
}
/** Where Claude works now: the project of the file it used last, else the session's folder. */
async function workingRoot($: EngineInterface) {
  for (const f of touched.slice(-30).reverse()) {
    const root = f.replaceAll('\\', '/').includes('/.claude/') ? '' : await projectOf($, f)
    if (root) return root
  }
  return (await $.session.root()).replaceAll('\\', '/')
}
async function mode($: EngineInterface, root: string): Promise<Mode> {
  const saved = await load<{ all?: Mode; projects?: Record<string, Mode>; sessions?: Record<string, Mode> }>($, `${dir}/codebase.json`)
  return saved?.sessions?.[current] ?? saved?.projects?.[norm(root)] ?? saved?.all ?? 'off'
}
/** A folder Claude names must be one this session already works in, so the map never opens a door the permissions keep shut. */
async function mayAsk($: EngineInterface, folder: string) {
  const f = norm(folder).replace(/\/$/, '')
  if (f.split('/').includes('..')) return false
  const own = [norm(await $.session.root()), norm(await $.session.cwd())]
  for (const t of touched.slice(-200)) own.push(norm(await projectOf($, t)))
  return own.some(o => o && (f === o || f.startsWith(`${o}/`)))
}

// ---- Which skills Claude sees ----

const tokensOf = (text: string) => Math.ceil(text.length / 4)
/** The listing Claude Code sends, with the descriptions or the whole lines of skills that were not picked taken out. */
function trimListing(text: string, picked: Set<string>, show: Show) {
  let own = true
  const counts = { all: 0, kept: 0, shortened: 0, hidden: 0 }
  const out: string[] = []
  for (const line of text.split('\n')) {
    const name = /^- ([^\s:]+(?::[^\s:]+)*)(?::? .*|:)?$/.exec(line)?.[1]
    if (name === undefined) { if (own || line.trim() === '') out.push(line); continue } // the rest of a description goes with its skill
    counts.all++
    own = picked.has(name)
    if (own) { counts.kept++; out.push(line) }
    else if (show === 'focused') { counts.shortened++; out.push(`- ${name}`) }
    else counts.hidden++
  }
  return { text: out.join('\n'), counts }
}

async function load<T>($: EngineInterface, file: string): Promise<T | undefined> {
  try {
    if (!(await $.fs.exists(file))) return undefined
    return JSON.parse(await $.fs.read(file)) as T
  } catch {
    return undefined
  }
}
async function save($: EngineInterface, file: string, value: unknown) {
  // One write at a time: calls run side by side and may save the same file.
  const mine = saving.catch(() => {}).then(async () => {
    await $.fs.write(`${file}.tmp`, JSON.stringify(value))
    await $.fs.rename(`${file}.tmp`, file)
  })
  saving = mine
  await mine
}
/** A message the user wrote in the Skill Deck window. */
const isOwn = (o: { kind: string; name?: string }) => o.kind === 'plugin' && o.name === 'skill-deck'

async function announce($: EngineInterface, status: string, model?: string) {
  const id = await $.session.id()
  if (current && current !== id) await $.fs.remove(`${dir}/sessions/${current}.json`).catch(() => {})
  current = id
  await save($, `${dir}/sessions/${id}.json`, {
    id, cwd: await $.session.cwd(), root: await $.session.root(), status, model: model ?? (await $.session.model()), models,
    effort: own && own.effort === undefined ? '' : (picked ?? own?.effort ?? ''), picked, remote: true, efforts: own && own.effort === undefined ? [] : LEVELS, updatedAt: await $.clock.now(),
  })
}
async function markLoaded($: EngineInterface, how: Loaded['how'], matches: (s: Skill) => boolean) {
  if (!state) return
  const hit = state.skills.find(s => matches(s) && !state!.loaded.some(l => l.id === s.id))
  if (!hit) return
  state.loaded.push({ id: hit.id, how, at: await $.clock.now() })
  await save($, `${dir}/state/${current}.json`, state)
}

function describe(pick: Selection) {
  const focus = pick.focus?.length
    ? `\nThe user marked these paths in the codebase map as the focus of this request. Start there and avoid reading unrelated files:\n${pick.focus.map(f => `- ${f}`).join('\n')}`
    : ''
  const lines = pick.skills.map(s =>
    s.native ? `- ${s.name}: call the Skill tool with skill "${s.name}"` : `- ${s.name}: read ${s.path}`)
  const text = pick.skills.length
    ? `The user picked these skills in Skill Deck for ${pick.scope === 'prompt' ? 'this request only' : 'this session'}. ` +
      `Load each one before continuing, then apply it where it fits:\n${lines.join('\n')}`
    : focus ? '' : 'The user cleared their Skill Deck selection. Stop applying skills selected there earlier.'
  return (text + focus).trim()
}
async function settle($: EngineInterface, pick: Selection, was: string) {
  needsRepeat = false
  await $.fs.remove(`${dir}/queue/${current}.json`).catch(() => {})
  state = { token: pick.token, scope: pick.scope, deliveredAt: await $.clock.now(), skills: pick.skills, loaded: [], focus: pick.focus ?? [], show: pick.show ?? 'standard' }
  await save($, `${dir}/state/${current}.json`, state)
  // The listing already in the conversation is asked for again, with the new choice.
  if (was !== 'standard' || state.show !== 'standard') $.ui.invalidate('prompt.attachment')
}

// The same change as the Model row in /config: from Claude's next step, and as the default for new sessions.
async function switchModel($: EngineInterface) {
  const file = `${dir}/model/${current}.json`
  const model = current ? (await load<{ model: string }>($, file))?.model : undefined
  if (!model) return
  await $.fs.remove(file)
  if (!models.includes(model)) return
  const { deny } = await $.config.set({ key: 'model', value: model })
  $.ui.toast(deny ? `Skill Deck could not switch the model: ${deny}` : `Skill Deck switched the model to ${model}`)
  if (!deny) await announce($, 'idle', model)
}

async function switchEffort($: EngineInterface) {
  const file = `${dir}/effort/${current}.json`
  const asked = current ? await load<{ effort: string }>($, file) : undefined
  if (!asked) return
  await $.fs.remove(file)
  const level = LEVELS.find(l => l === asked.effort)
  if (!level && asked.effort !== 'default') return
  picked = level
  $.ui.toast(level ? `Skill Deck set the effort to ${level} for this session` : 'Skill Deck: effort is back to your Claude Code setting')
  await announce($, 'idle')
}

// What the user wrote in Skill Deck for this session, or the wish to stop. Claude Code's own calls do it; an old request is dropped.
async function hear($: EngineInterface) {
  const file = `${dir}/say/${current}.json`
  const asked = current ? await load<{ text?: string; stop?: boolean; at: number }>($, file) : undefined
  if (!asked) return
  await $.fs.remove(file)
  if (typeof asked.at !== 'number' || Math.abs((await $.clock.now()) - asked.at) > 60_000) return
  if (asked.stop) {
    if (turn) await $.turn.abort({ turnId: turn })
    return
  }
  const text = typeof asked.text === 'string' ? asked.text.slice(0, 20_000).trim() : ''
  // While Claude works, it reads the message at its next step.
  if (text) await $.prompt.submit(turn ? { text, wait: false } : { text })
}

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    const own = await $.env.get('SKILL_DECK_DATA') // tests keep apart from the installed copy
    const base = await $.env.get('LOCALAPPDATA')
    if (!own && !base) return next(e)
    dir = (own ?? `${base}/SkillDeck`).replaceAll('\\', '/')
    await $.command.register({ name: 'deck', description: 'Open Skill Deck for this session' })
    if (await $.fs.exists(`${dir}/skill-deck.exe`)) {
      await $.tool.register({
        name: 'codebase_map',
        description:
          'Local index of this project. Use it before Glob, Grep or reading folders to find where something is implemented: describe the task or give names, and it returns ranked files with definitions, line ranges, imports, importers and tests. Then read only those lines. ' +
          'op: find (default; empty query = overview), refs (lines mentioning a name), impact (what depends on a file), outline (definitions of a file), changed (uncommitted files). Use Grep for exact text, or when the answer is not enough.',
        inputSchema: {
          type: 'object',
          properties: {
            query: { type: 'string', description: 'Task words, names or a path' },
            op: { type: 'string', enum: ['find', 'refs', 'impact', 'outline', 'changed'] },
            below: { type: 'string', description: 'Only this folder of the project' },
            limit: { type: 'number' },
            folder: { type: 'string', description: 'Another project this session works in, absolute' },
          },
        },
        isDeferred: false, isReadOnly: true, isConcurrencySafe: true, title: 'Codebase map',
      })
    }
    if (e.isInteractive || (await $.env.get('SKILL_DECK_HEADLESS'))) {
      const row = (await $.config.list()).find(r => r.key === 'model')
      models = row && !row.isLocked ? (row.options ?? []) : []
      const before = await load<{ picked?: string }>($, `${dir}/sessions/${await $.session.id()}.json`).catch(() => undefined)
      picked = LEVELS.find(l => l === before?.picked)
      await announce($, 'idle')
      state = await load<State>($, `${dir}/state/${current}.json`)
      events = (await load<Event[]>($, `${dir}/activity/${current}.json`)) ?? []
      touched = (await load<string[]>($, `${dir}/touched/${current}.json`)) ?? []
      await record($, { kind: 'start' })
      const root = await workingRoot($)
      // Read the project now, so the first question does not wait for it.
      if ((await mode($, root)) !== 'off' && (await $.fs.exists(`${dir}/skill-deck.exe`))) void ask($, { root, op: 'warm' }, 0)
      $.clock.every(700, async () => {
        await hear($).catch(err => $.ui.toast(`Skill Deck could not pass that on: ${err instanceof Error ? err.message : String(err)}`))
      })
      $.clock.every(1500, async () => {
        if (models.length) await switchModel($).catch(() => {})
        await switchEffort($).catch(() => {})
      })
    }
    return next(e)
  })

  on('turn.start', async ($, e, next) => {
    if (e.agentId === undefined) turn = e.turnId
    return next(e)
  })

  // Only the main conversation; subagents keep the effort they were started with.
  on('turn.step', async function* ($, e, next) {
    if (!dir || !current || e.agentId !== undefined) return yield* next(e)
    const before = own
    own = { effort: e.effort, model: e.model }
    // The user changed it in Claude Code after choosing here: the later choice counts.
    if (picked && before?.model === e.model && before.effort !== e.effort) picked = undefined
    if (before?.effort !== e.effort || before?.model !== e.model) await announce($, 'busy').catch(() => {})
    return yield* next(picked && e.effort !== undefined ? { ...e, effort: picked } : e)
  })

  on('session.state', async ($, e, next) => {
    if (e.status === 'idle') turn = undefined
    if (dir && current) await announce($, e.status)
    return next(e)
  })

  on('session.end', async ($, e, next) => {
    if (dir && current) await $.fs.remove(`${dir}/sessions/${current}.json`).catch(() => {})
    await record($, { kind: 'end' })
    stopServer($)
    current = ''
    state = undefined
    events = []
    touched = []
    isFirstPrompt = true
    return next(e)
  })

  on('session.compact', async ($, e, next) => {
    needsRepeat = state?.scope === 'session'
    return next(e)
  })

  on('command.run', { command: 'deck' }, async $ => {
    const exe = `${dir}/skill-deck.exe`
    if (!(await $.fs.exists(exe))) return { text: `Skill Deck is not installed at ${exe}.` }
    await $.process.run([exe, '--session', await $.session.id()], { timeoutMs: 5000 })
    return { text: 'Skill Deck opened.' }
  })

  on('prompt.submit', async ($, e, next) => {
    // Only what the user typed takes a selection; slash commands, notifications and other plugins do not.
    // 'sdk' is a headless run: it is announced, and so has a `current`, only under SKILL_DECK_HEADLESS.
    if (!dir || !current || e.command || e.isMeta || !(['composer', 'bridge', 'sdk'].includes(e.origin.kind) || isOwn(e.origin))) return next(e)
    if ((await $.session.id()) !== current) await announce($, 'busy')
    const file = `${dir}/queue/${current}.json`
    let pick = await load<Selection>($, file)
    if (!pick && isFirstPrompt) {
      const saved = await load<{ all?: Skill[]; projects?: Record<string, Skill[]> }>($, `${dir}/defaults.json`)
      const skills = saved?.projects?.[norm(await $.session.root())] ?? saved?.all
      if (skills?.length) pick = { token: 'defaults', scope: 'session', skills }
    }
    if (!pick && needsRepeat && state) pick = { token: state.token, scope: 'session', skills: state.skills }
    isFirstPrompt = false
    askedMap = nudged = false
    const context: string[] = pick ? [describe(pick)] : []
    // The list of skills for this prompt is made while it enters, so the choice must hold before that.
    const before = state
    if (pick) state = { ...(state ?? { token: '', scope: '', deliveredAt: 0, loaded: [] }), skills: pick.skills, show: pick.show ?? 'standard', focus: pick.focus ?? [] }
    const root = await workingRoot($)
    if ((await mode($, root)) !== 'off' && e.text.trim().length > 7) {
      // Never hold a prompt back: without an index in time, Claude simply asks later.
      const found = await ask($, { root, op: 'hint', query: e.text, budget: 1100 }, 700)
      if (found?.files.length) {
        askedMap = true
        const where = norm(root) === norm(await $.session.root()) ? '' : ` in ${root}`
        context.push(`Likely places for this request${where}, from the local codebase map (path, then definitions with lines). Open the one that fits directly instead of searching for it; use codebase_map if none does:\n${found.text.trim()}`)
      }
      if (found) await record($, { kind: 'hint', files: found.files, ms: found.ms, tokens: found.files.length ? found.tokens + 45 : 0, symbols: found.symbols, considered: found.considered, state: found.state, root })
    }
    if (!context.length) return next(e)
    const entered = await next({ ...e, context: [...(e.context ?? []), ...context] })
    if ('drop' in entered) {
      state = before
      return entered
    }
    if (pick) await settle($, pick, before?.show ?? 'standard')
    return entered
  })

  on('prompt.attachment', { type: 'skill_listing' }, async ($, e, next) => {
    const show = state?.show ?? 'standard'
    const picked = new Set((state?.skills ?? []).filter(s => s.native).map(s => s.name))
    const before = tokensOf(e.text)
    const trimmed = show === 'standard' ? { text: e.text, counts: undefined } : trimListing(e.text, picked, show)
    if (dir && current && e.agentId === undefined) {
      const all = (e.text.match(/^- /gm) ?? []).length
      await save($, `${dir}/listing/${current}.json`, { show, before, after: tokensOf(trimmed.text), all, kept: all, shortened: 0, hidden: 0, ...trimmed.counts, at: await $.clock.now() }).catch(() => {})
    }
    return next(show === 'standard' ? e : { ...e, text: trimmed.text })
  })

  // Isolated means isolated: Claude cannot start a skill it was not shown. What the user types as /name still works.
  on('tool.call', { tool: 'Skill' }, async ($, e, next) => {
    const name = String((e as any).skill ?? (e as any).input?.skill ?? '').replace(/^\//, '')
    if (state?.show !== 'isolated' || !name || state.skills.some(s => s.name === name)) return next(e)
    return { deny: `The user limited this session to the skills picked in Skill Deck: ${state.skills.map(s => s.name).join(', ') || 'none'}.` }
  })

  on('turn.complete', async ($, e, next) => {
    const done = await next(e)
    if (dir && current && (e as any).agentId === undefined) {
      const { context, cost } = await $.session.usage({ breakdown: 'summary' })
      const b = context.breakdown
      await save($, `${dir}/context/${current}.json`, {
        at: await $.clock.now(), tokens: context.tokens, window: context.window, model: b?.modelLabel ?? b?.model,
        rows: b?.categories.map(c => ({ id: c.id, name: c.name, tokens: c.tokens, kind: c.kind })) ?? [],
        skills: b?.skills?.skillFrontmatter.map(s => ({ name: s.name, tokens: s.tokens, source: s.pluginName ?? s.source })) ?? [], skillTokens: b?.skills?.tokens ?? 0,
        memory: b?.memoryFiles ?? [], tools: b?.mcpTools.map(t => ({ name: t.name, server: t.serverName, tokens: t.tokens, loaded: t.isLoaded })) ?? [],
        api: b?.apiUsage ?? null, cost: (cost as any)?.usd ?? (cost as any)?.total ?? null,
      }).catch(() => {})
    }
    return done
  })

  on('tool.run', { tool: 'mcp__skill-deck__codebase_map' }, async ($, e) => {
    const arg = (k: string) => (e as any)[k] ?? (e as any).input?.[k]
    const [query, folder, op] = [String(arg('query') ?? '').slice(0, 600), String(arg('folder') ?? ''), String(arg('op') ?? 'find')]
    if (folder && !(await mayAsk($, folder))) return { deny: 'That folder is not a project of this session. Read a file in it first; then the map can answer for it.' }
    const root = folder || (await workingRoot($))
    const found = await ask($, { root, op, query, below: String(arg('below') ?? ''), limit: Number(arg('limit')) || 8, budget: 2400 }, 25000)
    if (!found || found.state === 'failed') return { deny: `The codebase map is not available${found ? `: ${found.text.slice(0, 200)}` : ''}. Use Grep and Glob.` }
    askedMap = true
    await record($, { kind: 'query', query: `${op === 'find' ? '' : `${op} `}${query}`.slice(0, 160), files: found.files, ms: found.ms, tokens: found.tokens, symbols: found.symbols, considered: found.considered, state: found.state, root })
    return { result: found.text, content: [{ type: 'text', text: found.text }] }
  })

  // Searching by hand. With the map on, Claude is reminded of it once a request; in strict mode the map comes first.
  // This guides the search tools only. Bash can still list files, so it is not a security boundary.
  on('tool.call', { tool: /^(Grep|Glob)$/ }, async ($, e, next) => {
    if (!dir || !current) return next(e)
    const root = await workingRoot($)
    const how = await mode($, root)
    if (how === 'strict' && !askedMap && e.agentId === undefined) {
      const { state: ready } = (await ask($, { root, op: 'status' }, 0)) ?? { state: 'failed' }
      if (ready === 'ready') return { deny: 'The user asked for the codebase map first. Call codebase_map with the words of the task; afterwards Grep and Glob work as usual.' }
    }
    const done = await next(e)
    if (done.deny !== undefined) return done
    await record($, { kind: 'search', note: e.tool })
    if (how === 'off' || askedMap || nudged || e.agentId !== undefined) return done
    nudged = true
    return { ...done, context: [...(done.context ?? []), 'codebase_map answers where things are with ranked paths and line ranges, usually in one call.'] }
  })

  // Applied while Claude is working: the main conversation reads the selection after its current tool call.
  on('tool.call', async ($, e, next) => {
    const done = await next(e)
    if (!dir || !current || isTaking || e.agentId || done.deny !== undefined) return done
    isTaking = true // calls run side by side; one of them delivers
    try {
      const pick = await load<Selection>($, `${dir}/queue/${current}.json`)
      if (!pick) return done
      await settle($, pick, state?.show ?? 'standard')
      return { ...done, context: [...(done.context ?? []), describe(pick)] }
    } finally {
      isTaking = false
    }
  })

  on('skill.prompt', async ($, e, next) => {
    const done = await next(e)
    await markLoaded($, 'skill', s => s.native && s.name === e.skill)
    return done
  })

  on('tool.call', { tool: /^(Read|Edit|Write|MultiEdit|NotebookEdit)$/ }, async ($, e, next) => {
    const file = String((e as any).file_path ?? (e as any).input?.file_path ?? (e as any).notebook_path ?? (e as any).input?.notebook_path ?? '')
    const isNew = e.tool === 'Write' && !!file && !(await $.fs.exists(file).catch(() => true))
    const done = await next(e)
    if (!file || !dir || !current) return done
    // Only what really happened counts: a refused or failed call changed nothing.
    const failed = done.deny !== undefined || (done as any).isError === true
    await record($, { kind: failed ? 'failed' : e.tool === 'Read' ? 'read' : isNew ? 'create' : 'edit', files: [file], note: e.agentId === undefined ? undefined : 'subagent' })
    if (failed) return done
    if (e.tool === 'Read' && state) await markLoaded($, 'file', s => !s.native && norm(s.path) === norm(file))
    if (touched.at(-1) !== file) {
      touched = [...touched.filter(t => t !== file), file].slice(-500)
      await save($, `${dir}/touched/${current}.json`, touched).catch(() => {}) // only the map's colours depend on it
    }
    return done
  })
}
