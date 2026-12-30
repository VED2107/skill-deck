"""Builds a sample Claude Code home for screenshots and writes library.json for the website's demo.
Every skill here is invented for this purpose: no third-party or private text.   make.py <empty folder> <live pid>"""
import json, pathlib, shutil, sys
S = {
'Personal': '''
type-director|Choose and pair typefaces, set a type scale, and tune tracking and leading for editorial, portfolio and product pages.
scroll-choreography|Plan scroll-linked motion for cinematic pages: pinned scenes, scrubbed timelines, reveals and calm endings. Covers reduced motion.
interaction-polish|Refine hover, press, focus and drag interactions until an interface feels immediate. Advanced gestures, springs and interruption.
case-study-writer|Write portfolio case studies that show the problem, the decision and the result without filler.
color-room|Build a palette from one material, test contrast on every surface, and name colours by the job they do.
release-notes|Turn merged pull requests into release notes people read.
bug-diary|Investigate a bug in small written steps: reproduce, narrow, explain, then fix the cause.
sql-second-look|Review a slow Postgres query plan, find the missing index and explain the trade.
quiet-commits|Split a messy working tree into small commits with honest messages.
meeting-to-plan|Turn rough notes into a plan with owners, risks and the first task.
''',
'studio-kit': '''
cinematic-hero|Compose a cinematic opening for a landing page or portfolio: one image, one line, one reveal.
grid-and-rhythm|Set a layout grid and vertical rhythm for editorial web design, then break it once on purpose.
webgl-moment|Add one WebGL scene to a portfolio site with a budget, a fallback and a reason. Interactive shaders and depth.
page-transitions|Continuous transitions between pages with shared elements and view transitions.
photo-direction|Direct product and portrait photography: light, crop, grade and consistent framing.
portfolio-structure|Decide what a portfolio shows first, what it leaves out and how a visitor moves between projects.
brand-voice|Define a brand voice with examples of what it says and what it never says.
logo-geometry|Draw a logo mark on a small set of angles and check it from 16 pixels to a poster.
motion-tokens|Name durations, curves and springs as design tokens and apply them across a product.
sound-of-ui|Add restrained interface sound with a mute switch and no surprises.
''',
'frontend-lab': '''
react-render-audit|Find unnecessary React renders and fix them at the right level.
css-container-first|Lay out components with container queries, subgrid and logical properties.
form-that-forgives|Build accessible forms: labels, errors, autofill, recovery and keyboard order.
next-cache-map|Explain what a Next.js route caches, for how long and what clears it.
bundle-diet|Measure a frontend bundle and remove what no visitor needs.
image-pipeline|Serve responsive images in modern formats with correct sizes and no layout shift.
theme-switch|Light and dark themes from one token set, without a flash on load.
table-stakes|Data tables that sort, resize, virtualise and still work with a screen reader.
''',
'Plugin: testkit': '''
write-first-test|Start from the smallest failing test that proves the behaviour, then make it pass.
flaky-hunt|Find why a test sometimes fails: time, order, network or shared state.
browser-journeys|Browser tests for the few journeys that must never break. Playwright.
visual-diff|Compare screenshots before and after a design change and review the differences.
review-the-diff|Review a diff for correctness first, then risk, then style. Quotes the line for each finding.
contract-tests|Check that an API and its clients still agree.
load-in-small|A short load test that finds the first thing to break.
''',
'Plugin: shipyard': '''
preview-deploys|A preview address for every branch, with safe defaults for secrets.
ci-in-minutes|Make a CI pipeline faster by measuring it, caching the right things and running in parallel.
docker-slim|Small, repeatable Docker images with a non-root user.
terraform-review|Read a Terraform plan and point at what would be replaced or exposed.
rollback-first|Write the way back before the deploy, then rehearse it.
incident-notes|Keep a timeline during an incident and write a short review after it.
''',
'Plugin: guardrail': '''
threat-model-lite|A one-page threat model: what we protect, from whom and what we accept.
secret-sweep|Look for keys and tokens in a repository and its history, and explain how to rotate them.
auth-review|Security review of sign-in, sessions and access checks, route by route.
dependency-watch|Judge an update or advisory by what the project really calls.
input-boundaries|Validate untrusted input where it enters and nowhere else. Security.
''',
'Plugin: docsmith': '''
readme-that-works|A README a stranger can follow from clone to running.
api-reference|Document an API from its types, with one real example each.
pdf-reports|Create clean PDF reports with tables, page numbers and a cover.
spreadsheet-care|Read and write xlsx files without losing formulas or formats.
slides-with-a-point|Presentation slides where each one makes a single claim.
''',
'data-desk': '''
schema-in-steps|Change a database schema in steps that are safe while the app runs. Migration.
postgres-basics|Keys, indexes and constraints for a new Postgres schema.
queue-or-cron|Choose between a queue, a schedule and doing it now. Backend.
api-errors|Error shapes an API client can act on. Backend design.
python-scripts|One-file Python tools with a clear command line.
cache-with-care|What to cache in a backend, for how long and how it is cleared.
''',
'agent-notes': '''
mcp-server-starter|Write a small MCP server with one tool, tests and clear errors.
skill-writer|Write a skill: a short trigger, clear steps and nothing the model already knows.
context-budget|Measure what fills an agent's context and trim it.
subagent-brief|Brief a subagent so it returns an answer, not a diary.
''',
'This project': '''
atlas-house-style|How this portfolio looks and sounds: type, colour, motion and the words we avoid.
atlas-add-project|Add a project to the portfolio: content file, images, preview card and checks.
''',
'Commands': '''
morning|Summarise what changed since yesterday and what is blocked.
ship-check|Type check, lint and test, then list what is left before release.
''' }
rows = [(src, *l.split('|', 1)) for src, t in S.items() for l in t.strip().splitlines()]
PRESETS = {'Portfolio build': ['type-director', 'scroll-choreography', 'studio-kit/cinematic-hero', 'interaction-polish'],
           'Careful release': ['testkit:write-first-test', 'testkit:review-the-diff', 'shipyard:rollback-first'],
           'Security pass': ['guardrail:threat-model-lite', 'guardrail:auth-review', 'guardrail:secret-sweep']}
FAVORITES = ['scroll-choreography', 'type-director', 'testkit:review-the-diff', 'bug-diary', 'studio-kit/portfolio-structure']
pathlib.Path(__file__).with_name('library.json').write_text(json.dumps({'skills': [{'source': s, 'name': (s[8:] + ':' + n if s.startswith('Plugin: ') else n), 'description': d} for s, n, d in rows],
    'presets': {k: [x.split('/')[-1] for x in v] for k, v in PRESETS.items()}, 'favorites': [x.split('/')[-1] for x in FAVORITES]}, indent=1), 'utf-8')
if len(sys.argv) < 3: sys.exit()
root = pathlib.Path(sys.argv[1]).resolve(); pid = int(sys.argv[2]); H = root / 'home'; C = H / '.claude'; D = root / 'data'
if root.exists(): assert (root / 'demo.marker').exists(), 'not a demo folder'; shutil.rmtree(root)
def put(p, t): p.parent.mkdir(parents=True, exist_ok=True); p.write_text(t if isinstance(t, str) else json.dumps(t), 'utf-8')
put(root / 'demo.marker', ''); atlas = root / 'atlas-portfolio'; harbor = root / 'harbor-api'; plugins = {}
for s, n, d in rows:
    body = f'---\nname: {n}\ndescription: "{d}"\n---\n\n' + '# Sample skill for Skill Deck screenshots.\n' * (12 + len(d) % 40)
    base = C / 'skills' if s == 'Personal' else atlas / '.claude/skills' if s == 'This project' else C / 'plugins/cache' / s[8:] / 'skills' if s.startswith('Plugin') else C / 'skills' / s
    if s == 'Commands': put(C / f'commands/{n}.md', body); continue
    if s.startswith('Plugin'): plugins[f'{s[8:]}@sample'] = [{'installPath': str(base.parent)}]
    put(base / n / 'SKILL.md', body)
put(C / 'settings.json', {'enabledPlugins': {k: True for k in plugins}}); put(C / 'plugins/installed_plugins.json', {'plugins': plugins})
put(atlas / 'package.json', {'dependencies': {'next': '16', 'react': '19', 'gsap': '3', 'tailwindcss': '4'}}); put(atlas / 'tsconfig.json', '{}'); (atlas / '.git').mkdir()
put(harbor / 'package.json', {'dependencies': {'pg': '8'}}); put(harbor / 'Dockerfile', ''); (harbor / '.git').mkdir()
low = lambda p: str(p).replace('\\', '/').lower()
def rid(x): return x if ':' in x else low(C / 'skills' / x / 'SKILL.md')
put(D / 'config.json', {'hotkey': 'Ctrl+Shift+K', 'favorites': [rid(x) for x in FAVORITES], 'presets': {k: [x.split('/')[-1] for x in v] for k, v in PRESETS.items()}, 'reduce_motion': False})
code = pathlib.Path(sys.argv[3] if len(sys.argv) > 3 else H / 'base-ui').resolve(); touched = [str(code / x) for x in ('packages/react/src/dialog/root/DialogRoot.tsx', 'packages/react/src/dialog/store/DialogStore.ts', 'packages/react/src/utils/popups/index.ts')]
for i, (name, cwd, st) in enumerate([('atlas-portfolio', atlas, 'idle'), ('harbor-api', harbor, 'busy'), ('base-ui', code, 'busy')]):
    k = f'00000000-0000-4000-8000-00000000000{i}'
    put(C / f'sessions/{i}.json', {'kind': 'interactive', 'pid': pid, 'sessionId': k, 'cwd': str(cwd), 'name': name, 'status': st, 'updatedAt': 9 - i})
    put(D / f'sessions/{k}.json', {'id': k, 'remote': True, 'model': ['opus', 'sonnet', 'sonnet'][i], 'models': ['default', 'opus', 'sonnet', 'haiku'], 'effort': ['high', 'medium', 'medium'][i], 'efforts': ['low', 'medium', 'high', 'xhigh', 'max']})
put(D / 'touched/00000000-0000-4000-8000-000000000002.json', touched)
# A working session on Base UI, made up: what Claude read and changed, its context, and a short conversation.
import time
k = '00000000-0000-4000-8000-000000000002'; now = int(time.time() * 1000) - 6000; R = 'packages/react/src/'; full = lambda *v: [(code / R / x).as_posix() for x in v]
plan = [(540, 'hint', ['dialog/root/DialogRoot.tsx', 'dialog/popup/DialogPopup.tsx', 'dialog/store/DialogStore.ts', 'floating-ui-react/components/FloatingFocusManager.tsx']), (528, 'read', ['dialog/popup/DialogPopup.tsx']), (505, 'read', ['floating-ui-react/components/FloatingFocusManager.tsx']), (470, 'query', ['alert-dialog/root/AlertDialogRoot.tsx', 'drawer/root/DrawerRoot.tsx']), (455, 'read', ['alert-dialog/root/AlertDialogRoot.tsx']), (430, 'read', ['dialog/store/DialogStore.ts']),
        (330, 'hint', ['dialog/root/DialogRoot.tsx', 'dialog/root/DialogRoot.test.tsx', 'menu/root/MenuRoot.tsx']), (310, 'read', ['dialog/root/DialogRoot.test.tsx']), (240, 'search', []), (190, 'read', ['menu/root/MenuRoot.tsx']), (120, 'edit', ['dialog/store/DialogStore.ts']), (60, 'query', ['dialog/popup/DialogPopup.test.tsx']), (40, 'read', ['dialog/popup/DialogPopup.test.tsx']), (4, 'edit', ['dialog/popup/DialogPopup.tsx'])]
put(D / f'activity/{k}.json', [{'at': now - t * 1000, 'kind': kind, 'files': full(*f), 'root': code.as_posix(), **({'ms': 2.1, 'tokens': 160, 'symbols': 12, 'state': 'ready'} if kind in ('hint', 'query') else {}), **({'query': 'who closes the dialog'} if kind == 'query' else {})} for t, kind, f in plan if all((code / R / x).exists() for x in f)])
put(D / 'codebase.json', {'projects': {code.as_posix().lower(): 'first'}})
put(D / f'context/{k}.json', {'at': now, 'tokens': 61200, 'window': 200000, 'rows': [{'name': n, 'tokens': v, 'kind': 'used'} for n, v in (('Messages', 34100), ('System tools', 14100), ('Skills', 5200), ('System prompt', 4200), ('Memory files', 3600))]})
put(D / f'listing/{k}.json', {'show': 'standard', 'before': 5200, 'after': 5200, 'all': 65, 'kept': 65, 'shortened': 0, 'hidden': 0, 'at': now})
say = lambda who, *parts: json.dumps({'type': who, 'message': {'role': who, 'content': list(parts)}}, separators=(',', ':')); text = lambda t: {'type': 'text', 'text': t}; use = lambda n, **a: {'type': 'tool_use', 'id': n, 'name': n, 'input': a}
put(C / f'projects/demo/{k}.jsonl', '\n'.join([say('user', text('When a dialog closes, focus should go back to the button that opened it. In nested dialogs it does not.')),
    say('assistant', use('Read', file_path='DialogPopup.tsx')), say('assistant', use('Read', file_path='FloatingFocusManager.tsx')), say('assistant', use('mcp__skill-deck__codebase_map', query='who closes the dialog')),
    say('assistant', text('Found it. `DialogPopup` hands focus back when it closes, but a **nested dialog closes after its parent**. By then the button it remembers is gone.\n\n- The parent should keep the button that opened the first dialog\n- A nested dialog should ask its parent before it moves focus')),
    say('user', text('Do that, and add a test.')), say('assistant', use('Read', file_path='DialogRoot.test.tsx')), say('assistant', use('Edit', file_path='DialogStore.ts')), say('assistant', use('Bash', description='Run the dialog tests')), say('assistant', use('Edit', file_path='DialogPopup.tsx'))]) + '\n')
print(len(rows), 'skills')
