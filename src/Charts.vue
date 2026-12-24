<script setup lang="ts">
import { computed, ref } from 'vue'
import { ChartScatter, ChartColumn } from '@lucide/vue'
import { fields, field, results, db, chosen, inspect, title, toggle, type Machine } from './state'
const options = fields.filter((f) => f.kind === 'number')
const x = ref('power'),
  y = ref('base'),
  useFilter = ref(false),
  hist = ref(false)
const base = computed(() => (useFilter.value ? results.value : db.value))
const data = computed(() =>
  base.value
    .filter((m) => m.data[x.value] && (hist.value || m.data[y.value]))
    .map((m) => ({ x: +m.data[x.value], y: +m.data[y.value], m })),
)
function limits(values: number[]) {
  const a = Math.min(...values),
    b = Math.max(...values),
    pad = a === b ? Math.max(1, a * 0.05) : Math.max((b - a) * 0.045, 1e-8)
  const min = Math.max(a - pad, 0),
    max = b + pad
  const scale = 10 ** Math.floor(Math.log10((max - min) / 5))
  const step = [1, 1.25, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10, 12, 15, 20]
    .map((s) => s * scale)
    .find((step) => (Math.floor(min / step) + 5) * step >= max)!
  const low = Math.floor(min / step) * step,
    high = low + 5 * step
  return { low, high, step: (high - low) / 5, pos: (v: number) => (v - low) / (high - low) }
}
const X = computed(() => limits(data.value.map((d) => d.x))),
  Y = computed(() => limits(data.value.map((d) => d.y)))
const bins = computed(() => {
  const groups = Array.from({ length: 10 }, () => [] as Machine[])
  for (const d of data.value) groups[Math.min(9, Math.floor(X.value.pos(d.x) * 10))].push(d.m)
  return groups
})
const peak = computed(() => Math.max(1, ...bins.value.map((b) => b.length)))
const round = (n: number) => Number(n.toPrecision(6))
const hover = ref(''),
  focus = ref<Machine[]>([])
function point(d: { x: number; y: number; m: Machine }) {
  return d.m.data.name + '　' + d.x + ' ' + field(x.value).unit + ' / ' + d.y + ' ' + field(y.value).unit
}
function chooseChart(histogram: boolean) {
  hist.value = histogram
  hover.value = ''
  focus.value = []
}
</script>
<template>
  <div class="pagehead">
    <h1>参数分布</h1>
    <div class="grow" />
    <button :class="{ accent: !hist }" @click="chooseChart(false)"><ChartScatter />散点图</button
    ><button :class="{ accent: hist }" @click="chooseChart(true)"><ChartColumn />直方图</button>
  </div>
  <section class="panel library">
    <div class="tools row">
      <label class="inline"
        >横轴<select v-model="x" @change="focus = []">
          <option v-for="f in options" :value="f.key">{{ title(f) }}</option>
        </select></label
      >
      <label class="inline" v-if="!hist"
        >纵轴<select v-model="y" @change="focus = []">
          <option v-for="f in options" :value="f.key">{{ title(f) }}</option>
        </select></label
      >
      <span v-else>纵轴　机型数量</span>
      <div class="grow" />
      <label class="inline"
        ><input type="checkbox" v-model="useFilter" @change="focus = []" />仅筛选结果</label
      >
    </div>
    <div class="scroll grow">
      <div class="row tools">
        <b>{{ data.length }} 个有效机型</b
        ><span class="muted">未纳入 {{ base.length - data.length }} 个缺值机型</span>
        <div class="grow" />
        <span>{{ hover || '悬停查看数值，点击图形查看机型' }}</span>
      </div>
      <svg v-if="data.length" class="chart" viewBox="0 0 960 410">
        <g v-for="i in [0, 1, 2, 3, 4, 5]">
          <path
            :d="'M85 ' + (360 - i * 66) + ' H925 M' + (85 + i * 168) + ' 30 V360'"
            stroke="#e2ebe9"
            stroke-dasharray="4 4"
          />
          <text x="72" :y="365 - i * 66" text-anchor="end">
            {{ hist ? Math.ceil(peak / 5) * i : round(Y.low + i * Y.step) }}
          </text>
          <text :x="85 + i * 168" y="384" text-anchor="middle">{{ round(X.low + i * X.step) }}</text>
        </g>
        <g v-if="hist">
          <g v-for="(bin, i) in bins">
            <rect
              :x="88 + i * 84"
              :y="360 - (bin.length * 66) / Math.ceil(peak / 5)"
              width="78"
              :height="(bin.length * 66) / Math.ceil(peak / 5)"
              rx="3"
              @mouseenter="
                hover =
                  round(X.low + (i * X.step) / 2) +
                  ' – ' +
                  round(X.low + ((i + 1) * X.step) / 2) +
                  ' ' +
                  field(x).unit +
                  ' · ' +
                  bin.length +
                  ' 个'
              "
              @mouseleave="hover = ''"
              @click="focus = bin"
            />
            <text
              :x="127 + i * 84"
              :y="350 - (bin.length * 66) / Math.ceil(peak / 5)"
              text-anchor="middle"
            >
              {{ bin.length }}
            </text>
          </g>
        </g>
        <g v-else>
          <circle
            v-for="d in data"
            :cx="85 + 840 * X.pos(d.x)"
            :cy="360 - 330 * Y.pos(d.y)"
            r="7"
            :class="{ selected: chosen.includes(d.m.id) }"
            @mouseenter="hover = point(d)"
            @mouseleave="hover = ''"
            @click="focus = data.filter((p) => p.x === d.x && p.y === d.y).map((p) => p.m)"
          />
        </g>
      </svg>
      <div v-else class="empty">没有完整的参数数据，请更换维度或补充录入</div>
      <div v-if="focus.length" class="tools row wrap">
        <b>选中 {{ focus.length }} 个</b
        ><span v-for="m in focus" class="inline"
          ><input type="checkbox" :checked="chosen.includes(m.id)" @change="toggle(m.id)" /><button
            class="link"
            @click="inspect(m)"
          >
            {{ m.data.name }}
          </button></span
        >
      </div>
    </div>
    <footer class="pager">仅统计数值型参数　·　勾选图中机型可加入对比　·　橙色点表示已加入对比</footer>
  </section>
</template>
