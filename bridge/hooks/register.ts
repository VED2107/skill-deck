import type { EngineInterface, Register } from 'claude-code'

// Files under %LOCALAPPDATA%/SkillDeck are the only channel between the app and a session:
//   sessions/<id>.json  written here: who and where this session is
//   queue/<id>.json     written by the app: the selection waiting for this session
//   state/<id>.json     written here: what was delivered and what Claude has really loaded
//   touched/<id>.json   written here: files Claude read or changed, for the codebase map
//   model/<id>.json     written by the app: the model to switch this session to
//   effort/<id>.json    written by the app: how hard Claude should think in this session
//   defaults.json       written by the app: selections for every new session, or for one project
// Only the model request is looked for on a timer, so that it works while Claude waits. The queue is read when the user submits a prompt and, while Claude is working, after each tool call.
type Skill = { id: string; name: string; path: string; native: boolean }
type Selection = { token: string; scope: 'prompt' | 'session'; skills: Skill[]; focus?: string[] }
type Loaded = { id: string; how: 'skill' | 'file'; at: number }
type State = { token: string; scope: string; deliveredAt: number; skills: Skill[]; loaded: Loaded[] }

const norm = (p: string) => p.replaceAll('\\', '/').toLowerCase()

let dir = ''
let current = ''
let isFirstPrompt = true
let needsRepeat = false
let isTaking = false
let models: readonly string[] = []
const LEVELS = ['low', 'medium', 'high', 'xhigh', 'max'] as const
type Level = (typeof LEVELS)[number]
// `picked` is the level chosen in the app; `own` is what Claude Code itself would send, and for which model.
let picked: Level | undefined
let own: { effort?: Level | number; model: string } | undefined
let saving: Promise<void> = Promise.resolve()
let state: State | undefined
let touched: string[] = []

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
async function announce($: EngineInterface, status: string, model?: string) {
  const id = await $.session.id()
  if (current && current !== id) await $.fs.remove(`${dir}/sessions/${current}.json`).catch(() => {})
  current = id
  await save($, `${dir}/sessions/${id}.json`, {
    id, cwd: await $.session.cwd(), root: await $.session.root(), status, model: model ?? (await $.session.model()), models,
    effort: own && own.effort === undefined ? '' : (picked ?? own?.effort ?? ''), picked, efforts: own && own.effort === undefined ? [] : LEVELS, updatedAt: await $.clock.now(),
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
async function settle($: EngineInterface, pick: Selection) {
  needsRepeat = false
  await $.fs.remove(`${dir}/queue/${current}.json`).catch(() => {})
  state = { token: pick.token, scope: pick.scope, deliveredAt: await $.clock.now(), skills: pick.skills, loaded: [] }
  await save($, `${dir}/state/${current}.json`, state)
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

export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    const base = await $.env.get('LOCALAPPDATA')
    if (!base) return next(e)
    dir = `${base.replaceAll('\\', '/')}/SkillDeck`
    await $.command.register({ name: 'deck', description: 'Open Skill Deck for this session' })
    if (await $.fs.exists(`${dir}/skill-deck.exe`)) {
      await $.tool.register({
        name: 'codebase_map',
        description:
          'Look up where things are in this project before searching or reading files. Returns file paths, definitions with line numbers, imports and importers, never source text. ' +
          'Query with symbol or file names; an empty query gives the folder overview. Use Grep for text inside files.',
        inputSchema: { type: 'object', properties: { query: { type: 'string', description: 'Names to find, e.g. "checkout cart"' }, folder: { type: 'string', description: 'Absolute folder of the project, when it is not the session folder' } } },
        isDeferred: false, isReadOnly: true, isConcurrencySafe: true, title: 'Codebase map',
      })
    }
    if (e.isInteractive || (await $.env.get('SKILL_DECK_HEADLESS'))) {
      const row = (await $.config.list()).find(r => r.key === 'model')
      models = row && !row.isLocked ? (row.options ?? []) : []
      const before = await load<{ picked?: string }>($, `${dir}/sessions/${await $.session.id()}.json`).catch(() => undefined)
      picked = LEVELS.find(l => l === before?.picked)
      await announce($, 'idle')
      $.clock.every(1500, async () => {
        if (models.length) await switchModel($).catch(() => {})
        await switchEffort($).catch(() => {})
      })
    }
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
    if (dir && current) await announce($, e.status)
    return next(e)
  })

  on('session.end', async ($, e, next) => {
    if (dir && current) await $.fs.remove(`${dir}/sessions/${current}.json`).catch(() => {})
    current = ''
    state = undefined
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
    if (!dir || !current || e.command || e.isMeta || !['composer', 'bridge', 'sdk'].includes(e.origin.kind)) return next(e)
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
    if (!pick) return next(e)
    const entered = await next({ ...e, context: [...(e.context ?? []), describe(pick)] })
    if ('drop' in entered) return entered
    await settle($, pick)
    return entered
  })

  on('tool.run', { tool: 'mcp__skill-deck__codebase_map' }, async ($, e) => {
    const query = String((e as any).query ?? (e as any).input?.query ?? '').slice(0, 300)
    const folder = String((e as any).folder ?? (e as any).input?.folder ?? '') || (await $.session.root())
    const run = await $.process.run([`${dir}/skill-deck.exe`, '--map', folder, query], { timeoutMs: 90000 })
    if (run.exitCode !== 0) return { deny: `The codebase map failed: ${run.stderr.slice(0, 300)}` }
    return { result: run.stdout, content: [{ type: 'text', text: run.stdout }] }
  })

  // Applied while Claude is working: the main conversation reads the selection after its current tool call.
  on('tool.call', async ($, e, next) => {
    const done = await next(e)
    if (!dir || !current || isTaking || e.agentId || done.deny !== undefined) return done
    isTaking = true // calls run side by side; one of them delivers
    try {
      const pick = await load<Selection>($, `${dir}/queue/${current}.json`)
      if (!pick) return done
      await settle($, pick)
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

  on('tool.call', { tool: /^(Read|Edit|Write)$/ }, async ($, e, next) => {
    const done = await next(e)
    const file = String((e as any).file_path ?? (e as any).input?.file_path ?? '')
    if (!file || !dir || !current) return done
    if (e.tool === 'Read' && state) await markLoaded($, 'file', s => !s.native && norm(s.path) === norm(file))
    if (!touched.includes(file)) {
      touched = [...touched, file].slice(-500)
      await save($, `${dir}/touched/${current}.json`, touched).catch(() => {}) // only the map's colours depend on it
    }
    return done
  })
}
