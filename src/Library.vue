<script setup lang="ts">
import { computed, ref } from 'vue'
import {
  Plus,
  FileInput,
  Download,
  Columns3,
  Search,
  X,
  SlidersHorizontal,
  ArrowUpDown,
  ArrowUp,
  ArrowDown,
  ChevronRight,
  ChevronLeft,
  Database,
  Files,
  Trash2,
  GitCompareArrows,
  ArrowRight,
  RefreshCw,
} from '@lucide/vue'
import {
  db,
  results,
  visible,
  current,
  applied,
  q,
  filters,
  showFilters,
  filterError,
  searchBusy,
  chosen,
  selected,
  page,
  open,
  inspect,
  edit,
  startExport,
  resetFilters,
  sortKey,
  ascending,
  matchingKeys,
  toggle,
  newRule,
  askDelete,
  refresh,
  guard,
  demo,
  toast,
} from './state'
import Rules from './Rules.vue'
const per = ref(50),
  cols = computed(() => matchingKeys(visible.value))
const pages = computed(() => Math.max(1, Math.ceil(results.value.length / per.value)))
const slice = computed(() =>
  results.value.slice((current.value - 1) * per.value, current.value * per.value),
)
const checked = computed(() => new Set(chosen.value))
const all = computed(() => !!slice.value.length && slice.value.every((r) => checked.value.has(r.id)))
const maxPower = computed(() => Math.max(1, ...db.value.map((r) => Number(r.data.power || 0))))
function selectPage() {
  const ids = slice.value.map((r) => r.id)
  chosen.value = all.value
    ? chosen.value.filter((i) => !ids.includes(i))
    : [...new Set([...chosen.value, ...ids])]
}
function sort(k: string) {
  ascending.value = sortKey.value === k ? !ascending.value : true
  sortKey.value = k
  current.value = 1
}
function conditions() {
  showFilters.value = !showFilters.value
  if (showFilters.value && !filters.value.length) filters.value.push(newRule())
}
</script>
<template>
  <div class="pagehead">
    <h1>整机参数库</h1>
    <span class="count">{{ db.length }} 个机型</span>
    <button
      class="icon subtle"
      title="刷新本地数据"
      @click="
        guard(async () => {
          await refresh()
          toast('已刷新')
        })
      "
    >
      <RefreshCw />
    </button>
    <div class="grow" />
    <button v-if="db.length" @click="startExport('all')"><Download />全部导出</button>
    <button @click="open('increment')"><FileInput />增量导入</button>
    <button @click="open('batch')">批量录入</button>
    <button @click="edit()" class="primary"><Plus />新增机型</button>
  </div>
  <template v-if="!db.length">
    <section class="welcome panel">
      <div class="welcome-copy">
        <div class="eyebrow"><Database /> {{ demo ? '示例库' : '本地数据库' }} · 暂无机型</div>
        <h2>建立你的整机参数库</h2>
        <p>录入首个机型，或从 Excel 批量导入。<br />只需填写机型，其他参数可随时补充。</p>
        <div class="row">
          <button class="primary" @click="edit()"><Plus />新增机型</button
          ><button @click="open('batch')"><FileInput />导入 Excel</button>
        </div>
      </div>
      <img src="/tractor.svg" alt="拖拉机侧视工程图" />
    </section>
    <button v-if="!demo" class="try" @click="guard(() => refresh(true))">
      <span class="well"><Files /></span
      ><span
        ><b>浏览示例库</b
        ><small>使用 18 个虚构机型体验组合筛选、参数对比与智能选型。示例数据与本地库隔离。</small></span
      >
      <div class="grow" />
      <ArrowRight />
    </button>
  </template>
  <template v-else>
    <section class="panel library">
      <div class="tools row">
        <div class="search">
          <Search /><input v-model="q" id="search" placeholder="搜索机型、平台、发动机…" /><button
            v-if="q"
            class="icon"
            @click="q = ''"
          >
            <X /></button
          ><kbd v-else>Ctrl K</kbd>
        </div>
        <button :class="{ accent: showFilters || applied.length }" @click="conditions">
          <SlidersHorizontal />组合筛选 {{ applied.length || '' }}
        </button>
        <button class="link" v-if="q || filters.length" @click="resetFilters()">重置</button>
        <div class="grow" />
        <button @click="open('columns')"><Columns3 />显示列</button>
        <button :disabled="searchBusy || !results.length" @click="startExport('filtered')">
          <Download />导出查询结果
        </button>
      </div>
      <Rules v-if="showFilters" v-model="filters"
        ><div class="grow" />
        <button class="link" @click="filters = []">清空条件</button
        ><button @click="showFilters = false">收起</button></Rules
      >
      <div class="error" v-if="filterError">{{ filterError }}</div>
      <div class="scroll grow">
        <table class="models">
          <thead>
            <tr>
              <th class="check">
                <input type="checkbox" title="全选本页" :checked="all" @change="selectPage" />
              </th>
              <th
                v-for="f in cols"
                :class="{ pin: f.key === 'name', num: f.kind === 'number' }"
                @click="sort(f.key)"
              >
                {{ f.key === 'cab' ? '驾驶室 / 安全架' : f.label }} <small>{{ f.unit }}</small>
                <component :is="sortKey === f.key ? (ascending ? ArrowUp : ArrowDown) : ArrowUpDown" />
              </th>
              <th />
            </tr>
          </thead>
          <tbody>
            <tr
              v-for="m in slice"
              :class="{ picked: checked.has(m.id) }"
              :key="m.id"
              @click="inspect(m)"
            >
              <td class="check" @click.stop="toggle(m.id)">
                <input
                  type="checkbox"
                  :checked="checked.has(m.id)"
                  :aria-label="'选择 ' + m.data.name"
                  @click.stop="toggle(m.id)"
                />
              </td>
              <td
                v-for="f in cols"
                :class="{ pin: f.key === 'name', num: f.kind === 'number' }"
                :title="m.data[f.key]"
              >
                <span class="dash" v-if="!m.data[f.key]">—</span>
                <b v-else-if="f.key === 'name'">{{ m.data.name }}</b>
                <span class="meter" v-else-if="f.key === 'power'"
                  ><i><em :style="{ width: (100 * Number(m.data.power)) / maxPower + '%' }" /></i
                  >{{ m.data.power }}</span
                >
                <span
                  v-else-if="f.key === 'cab'"
                  :class="['pill', m.data.cab.includes('安全架') ? 'amber' : '']"
                  >{{ m.data.cab }}</span
                >
                <template v-else>{{ m.data[f.key] }}</template>
              </td>
              <td class="chev"><ChevronRight /></td>
            </tr>
          </tbody>
        </table>
        <div class="empty" v-if="!slice.length && !searchBusy">
          <Search />{{ filterError ? '请完善筛选条件' : '没有匹配的机型'
          }}<button @click="resetFilters">清除搜索和筛选</button>
        </div>
      </div>
      <div class="row pager">
        <span>{{ searchBusy ? '查询中…' : '共 ' + results.length + ' 个机型' }}</span><span class="muted"
          >·　— 表示未填写</span
        >
        <div class="grow" />
        <select v-model="per" @change="current = 1">
          <option v-for="n in [25, 50, 100, 200]" :value="n">{{ n }} 条 / 页</option>
        </select>
        <button class="icon" :disabled="current === 1" @click="current--"><ChevronLeft /></button
        >{{ current }} / {{ pages
        }}<button class="icon" :disabled="current >= pages" @click="current++"><ChevronRight /></button>
      </div>
    </section>
    <div class="tray row" v-if="chosen.length">
      <b>已选 {{ chosen.length }} 个机型</b><button class="link" @click="chosen = []">清空</button>
      <div class="grow" />
      <button class="dangerlink" @click="askDelete(selected)"><Trash2 />删除</button>
      <button @click="startExport('selected')"><Download />选中导出</button>
      <button class="primary" @click="page = 1" :disabled="chosen.length < 2">
        <GitCompareArrows />对比机型
      </button>
    </div>
  </template>
</template>
