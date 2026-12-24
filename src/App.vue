<script setup lang="ts">
import { computed, onMounted, ref, watch, nextTick } from 'vue'
import { invoke } from '@tauri-apps/api/core'
import {
  Database,
  ChevronDown,
  GitCompareArrows,
  Sparkles,
  ChartScatter,
  BookOpen,
  X,
  Pencil,
  Copy,
  Trash2,
  Check,
  Download,
  ArrowRightLeft,
  TableProperties,
} from '@lucide/vue'
import Library from './Library.vue'
import Compare from './Compare.vue'
import Ranking from './Ranking.vue'
import Charts from './Charts.vue'
import Fields from './Fields.vue'
import Batch from './Batch.vue'
import {
  db,
  ready,
  chosen,
  page,
  demo,
  modal,
  problem,
  busy,
  notice,
  path,
  open,
  guard,
  finish,
  refresh,
  active,
  edit,
  editing,
  draft,
  fields,
  groups,
  unit,
  toggle,
  askDelete,
  title,
  saveBatch,
  pendingDelete,
  slug,
  visible,
  compareKeys,
  platforms,
  scope,
  results,
  selected,
  searchBusy,
  exportRows,
  exportKeys,
  compareExport,
  exportFile,
  allKeys,
} from './state'
const nav = [
  ['参数库', TableProperties],
  ['机型对比', GitCompareArrows],
  ['智能选型', Sparkles],
  ['参数分布', ChartScatter],
] as const
const heading: Record<string, string> = {
  batch: '批量录入',
  increment: '增量导入',
  columns: '自定义显示列',
  params: '关注参数',
  export: '导出 Excel',
  delete: '删除机型',
  help: '使用说明',
  library: '切换数据库',
}
const columns = ref<string[]>([]),
  ids = ref(new Set<number>()),
  creating = ref(false),
  exportPage = ref(0),
  keyword = ref(''),
  dialog = ref<HTMLDialogElement>()
const exportList = computed(() =>
  exportRows.value.filter((m) => m.data.name.toLowerCase().includes(keyword.value.trim().toLowerCase())),
)
const pageSize = 100
const exportPageRows = computed(() =>
  exportList.value.slice(exportPage.value * pageSize, (exportPage.value + 1) * pageSize),
)
watch(keyword, () => (exportPage.value = 0))
function chooseScope(value: 'all' | 'filtered' | 'selected') {
  scope.value = value
  selectScope()
}
function selectScope() {
  ids.value = new Set(exportRows.value.map((m) => m.id))
  keyword.value = ''
  exportPage.value = 0
}
function saveExcel() {
  guard(() =>
    exportFile(
      exportRows.value.filter((m) => ids.value.has(m.id)),
      allKeys.filter((k) => exportKeys.value.includes(k)),
      scope.value === 'all' && ids.value.size !== db.value.length ? 'selected' : scope.value,
    ),
  )
}
let previousPlatform = ''
function changePlatformMode() {
  if (!creating.value) previousPlatform = draft.value.platform || ''
  creating.value = !creating.value
  draft.value.platform = creating.value ? '' : previousPlatform
  nextTick(() => document.getElementById('edit-platform')?.focus())
}
const options = computed(() =>
  fields
    .filter((f) => f.kind === 'text' && !['name', 'note', 'source'].includes(f.key))
    .map((f) => ({
      key: f.key,
      list:
        f.key === 'platform'
          ? platforms.value
          : [...new Set(db.value.map((m) => m.data[f.key]).filter(Boolean))].slice(0, 300),
    })),
)
watch(modal, async (id) => {
  if (!id) {
    dialog.value?.close()
    return
  }
  if (id === 'columns' || id === 'params')
    columns.value = [...(id === 'columns' ? visible.value : compareKeys.value)]
  if (id === 'export') selectScope()
  if (id === 'edit') creating.value = false
  await nextTick()
  if (!dialog.value?.open) dialog.value?.showModal()
  dialog.value?.querySelectorAll('.scroll').forEach((e) => (e.scrollTop = 0))
  if (id === 'edit') document.getElementById('edit-name')?.focus()
})
function close() {
  if (!busy.value) open('')
}
function save() {
  guard(async () => {
    if (creating.value && !draft.value.platform?.trim())
      throw Error('请填写新平台名称，或切回选择已有平台')
    const r = await saveBatch([draft.value], 'reject', false, editing.value)
    if (r.errors.length) throw Error(r.errors[0].replace(/^第 1 行 · /, ''))
    await refresh()
    finish('已保存 ' + draft.value.name)
  })
}
function remove() {
  guard(async () => {
    await invoke('remove', { demo: demo.value, keys: pendingDelete.value.map(slug) })
    await refresh()
    finish('已删除 ' + pendingDelete.value.length + ' 个机型')
  })
}
function switchDB() {
  guard(async () => {
    await refresh(!demo.value)
    finish(demo.value ? '已进入示例库' : '已回到本地库')
  })
}
onMounted(() => {
  guard(() => refresh())
  window.addEventListener('keydown', async (e) => {
    if (e.ctrlKey && e.key.toLowerCase() === 'k' && !modal.value) {
      e.preventDefault()
      page.value = 0
      await nextTick()
      ;(document.getElementById('search') as HTMLInputElement)?.select()
    }
  })
})
function applyColumns() {
  if (modal.value === 'columns') visible.value = columns.value
  else compareKeys.value = columns.value
  close()
}
</script>
<template>
  <header class="top">
    <div class="logo"><img src="/mark.svg" alt="" />TracBase</div>
    <nav>
      <button v-for="([text, icon], i) in nav" :class="{ current: i === page }" @click="page = i">
        <component :is="icon" />{{ text
        }}<span v-if="i === 1 && chosen.length">{{ chosen.length }}</span>
      </button>
    </nav>
    <div class="grow" />
    <button class="librarySwitch" :class="{ sample: demo }" @click="open('library')">
      <Database />{{ demo ? '示例库' : '本地库' }}<ChevronDown />
    </button>
    <button class="icon" @click="open('help')" title="使用说明"><BookOpen /></button>
  </header>
  <div class="demo" v-if="demo">
    示例库 · 机型参数均为虚构，所做修改在退出程序后清空。<button class="link" @click="switchDB">
      <ArrowRightLeft />返回本地库
    </button>
  </div>
  <div v-if="problem && !modal" class="error">
    {{ problem }} <button @click="guard(() => refresh())">重新加载</button>
  </div>
  <main v-if="ready">
    <Library v-if="page === 0" /><Compare v-else-if="page === 1" /><Ranking
      v-else-if="page === 2"
    /><Charts v-else />
  </main>
  <div v-else class="empty">正在打开本地数据库…</div>
  <datalist v-for="o in options" :id="o.key"><option v-for="v in o.list" :value="v" /></datalist>
  <dialog ref="dialog" :class="modal" @cancel.prevent="close">
    <template v-if="modal">
      <div class="modalhead row">
        <h3>
          {{
            modal === 'detail'
              ? active?.data.name
              : modal === 'edit'
                ? editing
                  ? '编辑机型'
                  : '新增机型'
                : heading[modal]
          }}
        </h3>
        <span v-if="demo" class="pill amber">示例库</span>
        <div class="grow" />
        <button class="icon" title="关闭" @click="close"><X /></button>
      </div>
      <div class="error" v-if="problem">{{ problem }}</div>
      <Batch v-if="modal === 'batch' || modal === 'increment'" :increment="modal === 'increment'" />
      <template v-else-if="modal === 'detail' || modal === 'edit'">
        <div class="hint">
          {{
            modal === 'edit'
              ? '仅机型必填。数值不带单位，未知留空，零值请填 0。'
              : '— 表示未填写。各数值按原始单位展示。'
          }}
        </div>
        <div class="scroll content grow">
          <section v-for="g in groups" class="entry">
            <h4>{{ g }}</h4>
            <div :class="modal === 'edit' ? 'form' : 'read'">
              <template v-for="f in fields.filter((f) => f.group === g)">
                <div v-if="modal === 'edit' && f.key === 'platform'" class="platform-editor">
                  <label for="edit-platform">平台</label>
                  <div class="row">
                    <input
                      id="edit-platform"
                      v-if="creating"
                      v-model="draft.platform"
                      maxlength="128"
                      placeholder="保存机型时创建，同名自动复用"
                    />
                    <select
                      v-else
                      id="edit-platform"
                      :value="draft.platform || ''"
                      @change="draft.platform = ($event.target as HTMLSelectElement).value"
                    >
                      <option value="">未指定平台</option>
                      <option v-for="p in platforms" :value="p">{{ p }}</option>
                    </select>
                    <button type="button" class="link" @click="changePlatformMode">
                      {{ creating ? '选择已有' : '+ 新建平台' }}
                    </button>
                  </div>
                </div>
                <label v-else-if="modal === 'edit'"
                  >{{ title(f) }}<b v-if="f.key === 'name'" class="bad"> *</b>
                  <textarea v-if="f.key === 'note'" rows="2" v-model="draft[f.key]" />
                  <input
                    v-else
                    :id="'edit-' + f.key"
                    v-model="draft[f.key]"
                    :list="f.kind === 'text' && f.key !== 'name' ? f.key : undefined"
                    :placeholder="f.hint"
                    :maxlength="f.key === 'name' ? 128 : 2000"
                  />
                </label>
                <div v-else-if="f.key !== 'name'" class="row datum">
                  <span>{{ f.label }}</span><b :class="{ dash: !active?.data[f.key] }">{{
                    active?.data[f.key] ? active.data[f.key] + unit(f) : '—'
                  }}</b>
                </div>
              </template>
            </div>
          </section>
        </div>
        <footer class="row actions" v-if="modal === 'edit'">
          <button @click="close">取消</button
          ><button class="primary" @click="save" :disabled="busy"><Check />保存机型</button>
        </footer>
        <footer class="row actions" v-else-if="active">
          <button class="icon bad" title="删除" @click="askDelete([active])"><Trash2 /></button>
          <div class="grow" />
          <button @click="toggle(active.id)">
            {{ chosen.includes(active.id) ? '移出对比' : '加入对比' }}</button><button
            @click="edit(active, true)"
          >
            <Copy />复制新增</button
          ><button class="primary" @click="edit(active)"><Pencil />编辑</button>
        </footer>
      </template>
      <template v-else-if="modal === 'columns' || modal === 'params'">
        <div class="scroll content"><Fields v-model="columns" /></div>
        <footer class="actions row">
          <button @click="close">取消</button><button class="primary" @click="applyColumns">应用</button>
        </footer>
      </template>
      <template v-else-if="modal === 'delete'">
        <div class="content scroll">
          <p>确定删除以下 {{ pendingDelete.length }} 个机型？此操作无法撤销。</p>
          {{ pendingDelete.map((r) => r.data.name).join('、') }}
        </div>
        <footer class="actions row">
          <button @click="close">取消</button
          ><button class="danger" :disabled="busy" @click="remove">确认删除</button>
        </footer>
      </template>
      <template v-else-if="modal === 'export'">
        <div v-if="!compareExport" class="row hint">
          <strong>导出范围</strong>
          <button :class="{ accent: scope === 'all' }" @click="chooseScope('all')">
            全部机型 {{ db.length }}
          </button>
          <button
            :class="{ accent: scope === 'filtered' }"
            :disabled="searchBusy || !results.length"
            @click="chooseScope('filtered')"
          >
            查询结果 {{ results.length }}
          </button>
          <button
            :class="{ accent: scope === 'selected' }"
            :disabled="!selected.length"
            @click="chooseScope('selected')"
          >
            已选机型 {{ selected.length }}
          </button>
          <span v-if="scope === 'all'">含当前搜索和筛选之外的机型</span>
          <span v-if="scope === 'selected'">保留跨页、跨筛选的勾选</span>
        </div>
        <div class="exportbody grow">
          <div class="scroll content">
            <div class="row">
              <b>已选 {{ ids.size }}</b>
              <div class="grow" />
              <button class="link" @click="ids = new Set(exportList.map((m) => m.id))">
                {{ keyword ? '仅选匹配' : '全选' }}
              </button>
              <button class="link" @click="ids.clear()">清空</button>
            </div>
            <input placeholder="查找机型" v-model="keyword" />
            <div class="row" v-if="exportList.length > pageSize">
              <button class="link" :disabled="!exportPage" @click="exportPage--">上一页</button>
              {{ exportPage + 1 }} / {{ Math.ceil(exportList.length / pageSize) }}
              <button
                class="link"
                :disabled="(exportPage + 1) * pageSize >= exportList.length"
                @click="exportPage++"
              >
                下一页
              </button>
            </div>
            <label class="inline" v-for="m in exportPageRows" :key="m.id"
              ><input type="checkbox" v-model="ids" :value="m.id" />{{ m.data.name }}</label
            >
          </div>
          <div class="scroll content"><Fields v-model="exportKeys" /></div>
        </div>
        <footer class="actions row">
          <span>{{ compareExport ? '横向对比，导出原始值' : '每个机型一行' }} · 未知值保留为空白</span>
          <div class="grow" />
          <button @click="close">取消</button>
          <button
            class="primary"
            :disabled="busy || !ids.size || (compareExport && exportKeys.length < 2)"
            @click="saveExcel"
          >
            <Download />保存 Excel（{{ ids.size }} 台）
          </button>
        </footer>
      </template>
      <template v-else>
        <div class="content scroll helptext">
          <h4>本地数据库</h4>
          <p>{{ path }}</p>
          <p>本地库离线保存。请关闭程序后复制数据库文件备份。示例库独立运行，重启即复原。</p>
          <template v-if="modal === 'help'">
            <h4>录入与反查</h4>
            <p>
              同一机型存在不同地区、变速箱或配置时，请在机型中添加后缀，记录来源与测量口径。快捷键 Ctrl +
              K 搜索全部参数，空格分隔的关键词须同时命中。组合筛选各项也须同时满足。
            </p>
            <p>
              速度与轮距支持多值，如 1200,
              1400–1600。区间相交表示至少有一个值符合要求，覆盖要求整段连续可用。每个条件分别判断。未知值仅通过「未填写」筛选。
            </p>
            <h4>对比与选型</h4>
            <p>
              在参数库勾选机型，进入对比页调整基准、显示差异。选型按全库计算，可载入当前筛选为必选条件。展开评分说明了解算法。推荐结果仅作方案参考，需复核实车及资料。
            </p>
            <h4>平台和增量导入</h4>
            <p>
              在基础信息里选择已有平台或新建平台，保存机型时生效。增量导入按机型匹配，默认只填空缺。要改写已有值请选择覆盖模式，核对逐行变化后再确认。整机库的全部导出不受搜索、筛选或翻页限制。
            </p>
            <h4>TracBase　1.1.0</h4></template
          >
          <p v-else>切换将清空当前筛选、勾选和选型条件。</p>
        </div>
        <footer class="row actions">
          <button @click="close">关闭</button
          ><button v-if="modal === 'library'" class="primary" @click="switchDB">
            切换至{{ demo ? '本地库' : '示例库' }}
          </button>
        </footer>
      </template>
      <div v-if="notice" class="toast">{{ notice }}</div>
    </template>
  </dialog>
  <div v-if="notice && !modal" class="toast">{{ notice }}</div>
</template>
