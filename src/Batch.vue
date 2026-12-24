<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import { FileSpreadsheet, Download, Plus, Trash2 } from '@lucide/vue'
import {
  busy,
  problem,
  demo,
  fields,
  title,
  allKeys,
  guard,
  saveBatch,
  refresh,
  finish,
  exportFile,
  type Report,
  type Plan,
  type Row,
} from './state'
const props = defineProps<{ increment: boolean }>()
const rowPlans = ref(new Map<number, Plan>())
const headers = ref(fields.map((f) => title(f))),
  mapping = ref([...allKeys]),
  sheet = ref('手动录入'),
  policy = ref(props.increment ? 'fill' : 'reject')
const rows = ref<string[][]>([[], [], []]),
  report = ref<Report>(),
  start = ref(0)
const grid = ref<HTMLElement>()
const pageSize = 40
const pageRows = computed(() => rows.value.slice(start.value, start.value + pageSize))
const normalized = (text: string) =>
  text
    .toLowerCase()
    .replace(/[（）]/g, (s) => (s === '（' ? '(' : ')'))
    .replace(/\s/g, '')
function match(text: string) {
  const alias: Row = {
    平台名称: 'platform',
    所属平台: 'platform',
    品牌: 'brand',
    发动机: 'engine',
    型号: 'name',
    机型名称: 'name',
    驾驶室: 'cab',
  }
  return (
    fields.find((f) => [f.key, f.label, title(f)].some((t) => normalized(t) === normalized(text)))
      ?.key ?? (Object.prototype.hasOwnProperty.call(alias, text.trim()) ? alias[text.trim()] : '')
  )
}
function load(data: string[][], name: string) {
  if (!data.length || !data[0].length) throw Error('没有可用表头')
  headers.value = data[0]
  mapping.value = headers.value.map(match)
  rows.value = data.slice(1)
  sheet.value = name
  start.value = 0
}
function importFile() {
  guard(async () => {
    const input = await invoke<{ rows: string[][]; name: string } | null>('import_sheet')
    if (input) load(input.rows, input.name)
  })
}
function paste(e: ClipboardEvent, i: number, j: number) {
  const s = e.clipboardData?.getData('text/plain')
  if (!s || !/[\t\n]/.test(s)) return
  e.preventDefault()
  const matrix = s
    .replace(/\r?\n$/, '')
    .split(/\r?\n/)
    .map((row) => row.split('\t'))
  if (matrix.length + i > 10001 || Math.max(...matrix.map((r) => r.length)) + j > 128) {
    problem.value = '粘贴区域过大，请使用 Excel 文件导入'
    return
  }
  if (i === 0 && j === 0 && matrix[0].some((t) => match(t) === 'name')) {
    if (matrix.some((r) => r.length > matrix[0].length)) {
      problem.value = '数据列数超过表头，请检查内容或直接打开文件'
      return
    }
    load(matrix, '剪贴板')
    return
  }
  if (matrix.some((r) => r.length + j > mapping.value.length)) {
    problem.value = '粘贴列数超出表格，请从首格粘贴含表头的数据'
    return
  }
  matrix.forEach((line, y) => {
    rows.value[i + y] ??= []
    line.forEach((v, x) => (rows.value[i + y][j + x] = v))
  })
}
watch(
  [rows, mapping, policy],
  () => {
    report.value = undefined
    rowPlans.value.clear()
    problem.value = ''
  },
  { deep: true, flush: 'pre' },
)
function run(preview: boolean) {
  guard(async () => {
    problem.value = ''
    const keys = mapping.value.filter(Boolean)
    if (!keys.includes('name')) throw Error('请将一列映射为机型')
    if (keys.length !== new Set(keys).size) throw Error('多列映射到同一参数，请检查列头')
    const lines: number[] = [],
      batch: Row[] = []
    rows.value.forEach((row, i) => {
      if (!row.some((v) => v?.trim())) return
      const item: Row = {}
      mapping.value.forEach((k, j) => {
        if (k && row[j]?.trim()) item[k] = row[j]
      })
      lines.push(i + 1)
      batch.push(item)
    })
    if (!batch.length) throw Error('请先填写机型数据')
    const expected = preview ? undefined : report.value?.plans.map((p) => p.version)
    if (!preview && !expected) throw Error('请先校验数据')
    const r = await saveBatch(batch, policy.value, preview, undefined, expected)
    rowPlans.value = new Map(r.plans.map((plan, i) => [lines[i], plan]))
    r.errors = r.errors.map((e) =>
      e.replace(/^第 (\d+) 行/, (_, n) => '第 ' + lines[Number(n) - 1] + ' 行'),
    )
    report.value = r
    if (preview && grid.value) grid.value.scrollLeft = 0
    if (!preview && !r.errors.length) {
      await refresh()
      finish('新增 ' + r.added + '，更新 ' + r.updated + '，跳过 ' + r.skipped)
    }
  })
}
function removeRow(i: number) {
  rows.value.splice(i + start.value, 1)
  if (start.value >= rows.value.length) start.value = Math.max(0, start.value - pageSize)
}
function addRow() {
  rows.value.push([])
  start.value = Math.floor((rows.value.length - 1) / pageSize) * pageSize
}
</script>
<template>
  <div class="tools row">
    <button :disabled="busy" @click="importFile"><FileSpreadsheet />打开 Excel</button
    ><button @click="guard(() => exportFile([], allKeys, 'template'))"><Download />下载模板</button>
    <div class="grow" />
    <label class="inline"
      >导入方式<select v-model="policy" :disabled="busy">
        <option value="fill">增量 · 新增并补空</option>
        <option value="merge">增量 · 新增并覆盖</option>
        <option value="skip">仅新增 · 跳过已有机型</option>
        <option value="reject">严格新增 · 同名报错</option>
      </select></label
    >
  </div>
  <div class="hint">
    <strong v-if="policy === 'fill'">按机型匹配，只补空缺，保留已有值（包括 0）。</strong>
    <strong v-else-if="policy === 'merge'" class="bad"
      >按机型匹配，导入的非空值将覆盖原值，空白不清除旧值。</strong
    >
    <strong v-else>只新增机型，不修改已有数据。</strong>
    未知平台随写入创建。打开 Excel
    会替换当前网格，读取第一张表，首行为表头。也可手填或从首格粘贴带表头数据。请核对单位及忽略列。
  </div>
  <div class="scroll grow gridscroll" ref="grid">
    <table class="grid">
      <thead>
        <tr>
          <th>#</th>
          <th v-if="rowPlans.size">预检结果</th>
          <th v-for="(h, j) in headers">
            <div :title="h">{{ h || '未命名列' }}</div>
            <select v-model="mapping[j]" :disabled="busy" :class="{ bad: !mapping[j] }">
              <option value="">忽略此列</option>
              <option v-for="f in fields" :value="f.key">{{ title(f) }}</option>
            </select>
          </th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, i) in pageRows" :key="i + start">
          <td>
            {{ i + 1 + start
            }}<button :disabled="busy" class="icon" title="移除此行" @click="removeRow(i)">
              <Trash2 />
            </button>
          </td>
          <td v-if="rowPlans.size" class="plan">
            <template v-if="rowPlans.get(start + i + 1)">
              <b>{{ rowPlans.get(start + i + 1)?.action }}</b>
              <div v-for="text in rowPlans.get(start + i + 1)?.details">{{ text }}</div>
            </template>
          </td>
          <td v-for="(_, j) in headers">
            <input
              :aria-label="headers[j] + ' 第' + (start + i + 1) + '行'"
              v-model="row[j]"
              :disabled="busy"
              :list="mapping[j] === 'platform' ? 'platform' : undefined"
              @paste="paste($event, i + start, j)"
            />
          </td>
        </tr>
      </tbody>
    </table>
  </div>
  <div class="row tools">
    <button :disabled="busy" @click="addRow"><Plus />添加行</button
    ><span>{{ sheet }} · {{ rows.length }} 行</span>
    <div class="grow" />
    <template v-if="rows.length > pageSize"
      ><button @click="start -= pageSize" :disabled="!start">上一页</button
      ><button @click="start += pageSize" :disabled="start + pageSize >= rows.length">
        下一页
      </button></template
    >
    <span v-if="demo" class="bad">示例库 · 不会持久保存</span>
  </div>
  <div class="error errors" v-if="report?.errors.length">
    <b>{{ report.errors.length }} 行有误，整批未写入</b>
    <div v-for="e in report.errors">{{ e }}</div>
  </div>
  <footer class="actions row">
    <span v-if="report && !report.errors.length"
      >校验通过 · 新增 {{ report.added }}，更新 {{ report.updated }}，跳过 {{ report.skipped }}</span
    >
    <div class="grow" />
    <button :disabled="busy" @click="run(true)">校验数据</button
    ><button
      class="primary"
      :disabled="busy || !report || !!report.errors.length || (!report.added && !report.updated)"
      @click="run(false)"
    >
      确认写入{{ demo ? '示例库' : '本地库' }}
    </button>
  </footer>
</template>
