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
  type Row,
} from './state'
const headers = ref(fields.map((f) => title(f))),
  mapping = ref([...allKeys]),
  sheet = ref('手动录入'),
  policy = ref('reject')
const rows = ref<string[][]>([[], [], []]),
  report = ref<Report>(),
  start = ref(0)
const pageSize = 40
const pageRows = computed(() => rows.value.slice(start.value, start.value + pageSize))
const normalized = (text: string) =>
  text
    .toLowerCase()
    .replace(/[（）]/g, (s) => (s === '（' ? '(' : ')'))
    .replace(/\s/g, '')
function match(text: string) {
  const alias: Row = { 品牌: 'brand', 发动机: 'engine', 型号: 'name', 机型名称: 'name', 驾驶室: 'cab' }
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
    const r = await saveBatch(batch, policy.value, preview)
    r.errors = r.errors.map((e) =>
      e.replace(/^第 (\d+) 行/, (_, n) => '第 ' + lines[Number(n) - 1] + ' 行'),
    )
    report.value = r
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
      >同名处理<select v-model="policy">
        <option value="reject">报错并取消整批</option>
        <option value="skip">跳过已有机型</option>
        <option value="merge">覆盖非空列，保留空列原值</option>
      </select></label
    >
  </div>
  <div class="hint">
    直接填写或从首格粘贴含表头的 Excel
    数据。读取首张工作表，首行为列名。请核对单位和列映射，忽略列不会写入。打开文件会替换当前表格。
  </div>
  <div class="scroll grow gridscroll">
    <table class="grid">
      <thead>
        <tr>
          <th>#</th>
          <th v-for="(h, j) in headers">
            <div :title="h">{{ h || '未命名列' }}</div>
            <select v-model="mapping[j]" :class="{ bad: !mapping[j] }">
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
            }}<button class="icon" title="移除此行" @click="removeRow(i)">
              <Trash2 />
            </button>
          </td>
          <td v-for="(_, j) in headers">
            <input
              :aria-label="headers[j] + ' 第' + (start + i + 1) + '行'"
              v-model="row[j]"
              @paste="paste($event, i + start, j)"
            />
          </td>
        </tr>
      </tbody>
    </table>
  </div>
  <div class="row tools">
    <button @click="addRow"><Plus />添加行</button><span>{{ sheet }} · {{ rows.length }} 行</span>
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
    ><button class="primary" :disabled="busy || !report || !!report.errors.length" @click="run(false)">
      确认写入{{ demo ? '示例库' : '本地库' }}
    </button>
  </footer>
</template>
