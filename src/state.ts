import { ref, computed, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import fields from './fields.json'
export { fields }
export type Field = (typeof fields)[number]
export type Row = Record<string, string>
export interface Machine {
  id: number
  rev: number
  data: Row
}
export type Rule = { key: string; op: string; a: string; b: string; hard: boolean; weight: number }
export type Hit = {
  id: number
  score: number
  eligible: boolean
  details: { points: number; reason: string; pass: boolean }[]
}
export type Plan = { version: [number, number] | null; action: string; details: string[] }
export type Report = { added: number; updated: number; skipped: number; errors: string[]; plans: Plan[] }
export const platforms = ref<string[]>([])
export const field = (key: string) => fields.find((f) => f.key === key)!
export const groups = [...new Set(fields.map((f) => f.group))]
export const allKeys = fields.map((f) => f.key)
export const title = (f: Field) => f.label + (f.unit ? ' (' + f.unit + ')' : '')
export const unit = (f: Field) => (f.unit ? ' ' + f.unit : '')
export const slug = (m: Machine) => [m.id, m.rev]
export const db = ref<Machine[]>([]),
  demo = ref(false),
  path = ref(''),
  page = ref(0),
  ready = ref(false)
export const byId = computed(() => new Map(db.value.map((m) => [m.id, m])))
export const modal = ref(''),
  notice = ref(''),
  problem = ref(''),
  busy = ref(false)
export const chosen = ref<number[]>([]),
  active = ref<Machine>(),
  editing = ref<Machine>(),
  draft = ref<Row>({})
export const selected = computed(() => chosen.value.map((i) => byId.value.get(i)!).filter(Boolean))
export const filters = ref<Rule[]>([]),
  q = ref(''),
  showFilters = ref(false),
  matches = ref<Hit[]>([])
export const rules = ref<Rule[]>([]),
  ranked = ref<Hit[]>([]),
  scored = ref(false),
  filterError = ref(''),
  scoreError = ref('')
export const visible = ref<string[]>(
  JSON.parse(localStorage.getItem('columns') || 'null') ?? [
    'name',
    'platform',
    'power',
    'brand',
    'drive',
    'base',
    'mass',
    'flow',
    'cab',
  ],
)
export const compareKeys = ref([...allKeys]),
  diffOnly = ref(false),
  useDelta = ref(false)
export const sortKey = ref(''),
  ascending = ref(true),
  current = ref(1)
export type ExportScope = 'all' | 'selected' | 'filtered' | 'compare'
export const scope = ref<ExportScope>('all')
export const exportKeys = ref<string[]>([])
export const compareExport = computed(() => scope.value === 'compare')
export const pendingDelete = ref<Machine[]>([])
export const searchBusy = ref(false)
let timer: number,
  serial = 0
export function toast(message: string) {
  notice.value = message
  window.clearTimeout(timer)
  timer = window.setTimeout(() => (notice.value = ''), 4500)
}
export function open(id: string) {
  problem.value = ''
  modal.value = id
}
export function inspect(m: Machine) {
  active.value = m
  open('detail')
}
export function edit(m?: Machine, copy = false) {
  editing.value = copy ? undefined : m
  draft.value = m ? { ...m.data } : {}
  if (copy) draft.value.name = ''
  open('edit')
}
export function askDelete(rows: Machine[]) {
  pendingDelete.value = rows
  open('delete')
}
export function toggle(id: number) {
  chosen.value = chosen.value.includes(id) ? chosen.value.filter((x) => x !== id) : [...chosen.value, id]
}
export function newRule(key = 'power', rank = false): Rule {
  return {
    key,
    op: field(key).kind === 'text' ? 'contains' : 'between',
    a: '',
    b: '',
    hard: !rank,
    weight: 5,
  }
}
export function resetFilters() {
  filters.value = []
  q.value = ''
  showFilters.value = false
}
export async function refresh(switchTo = demo.value) {
  const [file, rows, names] = await invoke<[string, Machine[], string[]]>('library', { demo: switchTo })
  platforms.value = names
  if (switchTo !== demo.value) {
    chosen.value = []
    resetFilters()
    rules.value = []
    page.value = 0
    demo.value = switchTo
  }
  path.value = file
  db.value = rows
  ready.value = true
  chosen.value = chosen.value.filter((i) => byId.value.has(i))
  scored.value = false
  ranked.value = []
  scoreError.value = ''
}
watch(visible, (v) => localStorage.setItem('columns', JSON.stringify(v)), { deep: true })
export const applied = computed(() =>
  filters.value.filter((r) => r.op === 'known' || r.op === 'missing' || r.a.trim() || r.b.trim()),
)
watch([db, q, () => JSON.stringify(applied.value), demo], () => {
  const id = ++serial
  current.value = 1
  filterError.value = ''
  if (!q.value.trim() && !applied.value.length) {
    matches.value = db.value.map((m) => ({ id: m.id, eligible: true, score: 0, details: [] }))
    searchBusy.value = false
    return
  }
  searchBusy.value = true
  window.setTimeout(async () => {
    if (id !== serial) return
    try {
      const result = await invoke<Hit[]>('search', {
        demo: demo.value,
        query: q.value,
        rules: applied.value,
        rank: false,
      })
      if (id === serial) matches.value = result
    } catch (e) {
      if (id === serial) {
        filterError.value = String(e)
        matches.value = []
      }
    } finally {
      if (id === serial) searchBusy.value = false
    }
  }, 140)
})
watch(
  rules,
  () => {
    scored.value = false
    ranked.value = []
    scoreError.value = ''
  },
  { deep: true },
)
export async function score() {
  const signature = JSON.stringify(rules.value),
    source = db.value
  try {
    const result = await invoke<Hit[]>('search', {
      demo: demo.value,
      query: '',
      rules: rules.value,
      rank: true,
    })
    if (signature === JSON.stringify(rules.value) && source === db.value) {
      ranked.value = result
      scored.value = true
      scoreError.value = ''
    }
  } catch (e) {
    scoreError.value = String(e)
  }
}
export const results = computed(() => {
  const rows = matches.value.map((m) => byId.value.get(m.id)!).filter(Boolean)
  const key = sortKey.value
  if (key) {
    const collator = new Intl.Collator('zh-CN', { numeric: true })
    rows.sort((a, b) => {
      const x = a.data[key],
        y = b.data[key]
      if (!x || !y) return Number(!x) - Number(!y)
      return (
        (field(key).kind === 'text' ? collator.compare(x, y) : parseFloat(x) - parseFloat(y)) *
        (ascending.value ? 1 : -1)
      )
    })
  }
  return rows
})
export function saveBatch(
  rows: Row[],
  policy: string,
  preview: boolean,
  edit: Machine | undefined = undefined,
  expected?: Plan['version'][],
) {
  return invoke<Report>('save', {
    demo: demo.value,
    rows,
    policy,
    preview,
    edit: edit ? slug(edit) : null,
    expected: expected ?? null,
  })
}
export async function guard(fn: () => Promise<void>) {
  if (busy.value) return
  busy.value = true
  problem.value = ''
  try {
    await fn()
  } catch (e) {
    problem.value = String(e)
  } finally {
    busy.value = false
  }
}
export function finish(message: string) {
  open('')
  toast(message)
}
export const exportRows = computed(() =>
  scope.value === 'all' ? db.value : scope.value === 'filtered' ? results.value : selected.value,
)
export function startExport(source: ExportScope, keys = allKeys) {
  scope.value = source
  exportKeys.value = [...keys]
  open('export')
}
export async function exportFile(rows: Machine[], keys: string[], mode: ExportScope | 'template') {
  const file = await invoke<string | null>('export_sheet', {
    demo: demo.value,
    selection: rows.map(slug),
    keys: ['name', ...keys.filter((k) => k !== 'name')],
    mode,
  })
  if (file) {
    if (mode === 'template') toast('模板已保存至 ' + file)
    else finish('已导出 ' + rows.length + ' 个机型至 ' + file)
  }
}
export function matchingKeys(keys: string[]) {
  return fields.filter((f) => keys.includes(f.key))
}
