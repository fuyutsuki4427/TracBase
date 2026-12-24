<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { Sparkles, ChevronDown, GitCompareArrows, Plus, Check } from '@lucide/vue'
import {
  rules,
  ranked,
  scored,
  scoreError,
  score,
  applied,
  db,
  byId,
  chosen,
  field,
  newRule,
  page,
  toggle,
  inspect,
} from './state'
import Rules from './Rules.vue'
const rejected = ref(false),
  expanded = ref<number[]>([])
const valid = computed(() => ranked.value.filter((h) => h.eligible))
const hits = computed(() => (rejected.value ? ranked.value.filter((h) => !h.eligible) : valid.value))
const names: Record<string, string> = {
  known: '已填写',
  missing: '未填写',
  is: '等于',
  one: '任一',
  contains: '包含',
  near: '目标',
  between: '范围',
  cover: '覆盖',
  equal: '等于',
  max: '越大越好',
  min: '越小越好',
}
function example() {
  rules.value = [
    { ...newRule(), a: '100', b: '180' },
    { ...newRule('base', true), op: 'near', a: '2500', b: '400', weight: 7 },
    { ...newRule('flow', true), op: 'max', a: '40', b: '120', weight: 3 },
  ]
}
watch(ranked, () => {
  rejected.value = !valid.value.length
  expanded.value = hits.value.slice(0, 1).map((h) => h.id)
})
watch(rejected, () => (expanded.value = hits.value.slice(0, 1).map((h) => h.id)))
const limit = ref(50)
watch([ranked, rejected], () => (limit.value = 50))
</script>
<template>
  <div class="pagehead">
    <h1>智能选型</h1>
    <span class="count">全库 {{ db.length }} 个机型</span>
    <div class="grow" />
    <button @click="page = 1"><GitCompareArrows />机型对比 ({{ chosen.length }})</button>
  </div>
  <div class="scroll flow">
    <section class="panel">
      <div class="row tools">
        <h3>设计需求</h3>
        <div class="grow" />
        <button
          class="link"
          v-if="applied.length"
          @click="rules = applied.map((r) => ({ ...r, hard: true }))"
        >
          使用当前筛选</button
        ><button class="link" @click="example()">载入示例需求</button
        ><button @click="rules = []" v-if="rules.length">清空</button>
      </div>
      <Rules v-model="rules" rank
        ><div class="grow" />
        <button class="primary" @click="score" :disabled="!db.length || !rules.length">
          <Sparkles />开始选型
        </button></Rules
      >
      <div class="error" v-if="scoreError">{{ scoreError }}</div>
      <details class="guidance">
        <summary>评分说明　·　必选项不满足即淘汰，按各项得分加权平均</summary>
        <p>
          匹配得 100 分，不匹配或缺失得 0
          分，缺失仍计入权重。显式要求「未填写」时，缺失算满足。所有条件都参与加权，权重为 1–10。
        </p>
        <p>
          接近目标按绝对偏差线性扣分，达到允许偏差时为 0
          分，超出才判定不满足。越大或越小越好时，仅在所填区间内线性评分，区间外不满足。多值参数按最符合该项需求的可选值计算，各项可能对应不同配置，须核对实际组合。
        </p>
      </details>
    </section>
    <div v-if="!db.length" class="empty">请先录入机型或切换到示例库</div>
    <template v-else-if="scored">
      <div class="row tabs">
        <button :class="{ accent: !rejected }" @click="rejected = false">
          推荐机型 {{ valid.length }}</button
        ><button :class="{ accent: rejected }" @click="rejected = true">
          已淘汰 {{ ranked.length - valid.length }}</button
        ><span class="muted">点击机型行查看评分依据</span>
      </div>
      <section v-for="(hit, index) in hits.slice(0, limit)" :key="hit.id" class="panel hit">
        <div
          class="row tools"
          @click="
            expanded.includes(hit.id)
              ? (expanded = expanded.filter((i) => i !== hit.id))
              : expanded.push(hit.id)
          "
        >
          <span class="seq">{{ index + 1 }}</span><button
            class="link"
            @click.stop="inspect(byId.get(hit.id)!)"
          >
            {{ byId.get(hit.id)?.data.name }}
          </button>
          <span class="muted"
            >{{ hit.details.filter((d) => d.pass).length }} / {{ rules.length }} 项满足</span
          >
          <div class="grow" />
          <span v-if="rejected" class="bad">未通过必选条件</span
          ><template v-else
            ><span class="bar"><i :style="{ width: hit.score + '%' }" /></span
            ><strong>{{ hit.score.toFixed(1) }} 分</strong></template
          >
          <button @click.stop="toggle(hit.id)">
            <component :is="chosen.includes(hit.id) ? Check : Plus" />{{
              chosen.includes(hit.id) ? '已加入' : '加入对比'
            }}</button
          ><ChevronDown />
        </div>
        <table v-if="expanded.includes(hit.id)">
          <thead>
            <tr>
              <th>参数</th>
              <th>要求</th>
              <th>实际值</th>
              <th>判定依据</th>
              <th>权重</th>
              <th>得分</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="(d, j) in hit.details">
              <td>
                {{ field(rules[j].key).label }} {{ field(rules[j].key).unit }}
                <span v-if="rules[j].hard" class="pill">必须</span>
              </td>
              <td>
                {{ names[rules[j].op] }} {{ rules[j].a || (rules[j].op === 'between' ? '0' : '') }}
                {{ rules[j].op === 'near' ? '±' : rules[j].b || rules[j].op === 'between' ? '–' : '' }}
                {{ rules[j].b || (rules[j].op === 'between' ? '∞' : '') }}
              </td>
              <td>{{ byId.get(hit.id)?.data[rules[j].key] ?? '—' }}</td>
              <td :class="{ bad: !d.pass }">{{ d.reason }}</td>
              <td>{{ rules[j].weight }}</td>
              <td>{{ d.points.toFixed(1) }}</td>
            </tr>
          </tbody>
        </table>
      </section>
      <button v-if="limit < hits.length" @click="limit += 50">
        显示更多（已展示 {{ limit }} / {{ hits.length }}）
      </button>
      <div v-if="!hits.length" class="empty">
        {{ rejected ? '所有机型均通过必选条件' : '没有满足全部必选条件的机型' }}
      </div>
    </template>
  </div>
</template>
