<script setup lang="ts">
import { computed } from 'vue'
import { X, Plus, Download, ListFilter } from '@lucide/vue'
import {
  chosen,
  selected,
  compareKeys,
  diffOnly,
  useDelta,
  db,
  matchingKeys,
  open,
  inspect,
  startExport,
  toggle,
  page,
} from './state'
function differs(k: string) {
  return new Set(selected.value.map((m) => m.data[k])).size > 1
}
const rows = computed(() =>
  matchingKeys(compareKeys.value).filter((f) => f.key !== 'name' && (!diffOnly.value || differs(f.key))),
)
function delta(k: string, value: string) {
  const diff = Number(value) - Number(selected.value[0].data[k])
  return (diff > 0 ? '+' : '') + Number(diff.toFixed(6))
}
</script>
<template>
  <div class="pagehead">
    <h1>机型对比</h1>
    <span class="count">{{ chosen.length }} 个机型</span>
    <div class="grow" />
    <button @click="open('params')"><ListFilter />关注参数</button>
    <button
      class="primary"
      :disabled="!rows.length || chosen.length < 2"
      @click="startExport(selected, ['name', ...rows.map((f) => f.key)], true)"
    >
      <Download />导出对比
    </button>
  </div>
  <section class="panel library">
    <div class="row tools">
      <select
        aria-label="添加对比机型"
        value=""
        @change="
          (e) => {
            const t = e.target as HTMLSelectElement
            if (t.value) toggle(Number(t.value))
            t.value = ''
          }
        "
      >
        <option value="">＋ 添加对比机型</option>
        <option v-for="m in db.filter((m) => !chosen.includes(m.id))" :value="m.id">
          {{ m.data.name }}
        </option>
      </select>
      <button v-if="chosen.length" class="link" @click="chosen = []">全部移除</button>
      <div class="grow" />
      <label class="inline"><input type="checkbox" v-model="diffOnly" />只看差异</label
      ><label class="inline"><input type="checkbox" v-model="useDelta" />显示与基准的差值</label>
    </div>
    <div class="scroll grow" v-if="chosen.length">
      <table class="compare">
        <thead>
          <tr>
            <th>参数 / 单位</th>
            <th v-for="(m, i) in selected">
              <div class="row">
                <button class="link" @click="inspect(m)">{{ m.data.name }}</button>
                <div class="grow" />
                <button class="icon" @click="toggle(m.id)"><X /></button>
              </div>
              <button
                v-if="i"
                class="link small"
                @click="chosen = [m.id, ...chosen.filter((id) => id !== m.id)]"
              >
                设为基准</button
              ><span v-else class="pill">基准机型</span>
            </th>
          </tr>
        </thead>
        <tbody v-for="(f, i) in rows">
          <tr v-if="rows[i - 1]?.group !== f.group" class="group">
            <td>{{ f.group }}</td>
            <td :colspan="chosen.length" />
          </tr>
          <tr>
            <td>
              {{ f.label }} <small>{{ f.unit }}</small>
            </td>
            <td
              v-for="(m, j) in selected"
              :class="{ changed: j && m.data[f.key] !== selected[0].data[f.key], dash: !m.data[f.key] }"
            >
              {{ m.data[f.key] ?? '—' }}
              <small
                class="delta"
                v-if="useDelta && j && f.kind === 'number' && m.data[f.key] && selected[0].data[f.key]"
                >{{ delta(f.key, m.data[f.key]) }}</small
              >
            </td>
          </tr>
        </tbody>
      </table>
      <div class="empty" v-if="!rows.length">当前没有可展示的参数，请调整关注参数或差异开关</div>
    </div>
    <div class="empty" v-else>
      从参数库勾选机型，或在上方逐一添加<button @click="page = 0"><Plus />前往参数库</button>
    </div>
    <footer class="pager">浅黄色标出与基准不同的值　·　— 表示未知，不计算差值</footer>
  </section>
</template>
