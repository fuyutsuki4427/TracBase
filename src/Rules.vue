<script setup lang="ts">
import { Plus, X } from '@lucide/vue'
import { field, groups, fields, title, newRule, type Rule } from './state'
const props = defineProps<{ rank?: boolean }>()
const items = defineModel<Rule[]>({ required: true })
function add() {
  const k = ['power', 'base', 'mass', 'flow', 'drive', 'cab'].find(
    (k) => !items.value.some((r) => r.key === k),
  )
  items.value.push(newRule(k, props.rank))
}
</script>
<template>
  <div class="rulebox">
    <div class="rule" v-for="(r, i) in items" :key="i">
      <span class="seq">{{ i + 1 }}</span>
      <select aria-label="参数" v-model="r.key" @change="Object.assign(r, newRule(r.key, rank))">
        <optgroup v-for="g in groups" :key="g" :label="g">
          <option v-for="f in fields.filter((f) => f.group === g)" :value="f.key">{{ title(f) }}</option>
        </optgroup>
      </select>
      <select aria-label="匹配方式" v-model="r.op" @change="r.a = r.b = ''">
        <template v-if="field(r.key).kind === 'text'"
          ><option value="contains">包含</option>
          <option value="is">完全匹配</option>
          <option value="one">等于任一</option></template
        >
        <template v-else>
          <option value="between">{{ field(r.key).kind === 'range' ? '区间相交' : '数值范围' }}</option>
          <option value="equal">{{ field(r.key).kind === 'range' ? '包含数值' : '精确值' }}</option>
          <option v-if="field(r.key).kind === 'range'" value="cover">覆盖区间</option>
          <template v-if="rank"
            ><option value="near">接近目标</option>
            <option value="max">越大越好</option>
            <option value="min">越小越好</option></template
          >
        </template>
        <option value="known">已填写</option>
        <option value="missing">未填写</option>
      </select>
      <div class="row bounds">
        <template v-if="!['known', 'missing'].includes(r.op)">
          <input
            v-model="r.a"
            :placeholder="
              field(r.key).kind === 'text'
                ? r.op === 'one'
                  ? '用 | 分隔多个选项'
                  : '输入关键词'
                : r.op === 'near'
                  ? '目标值'
                  : r.op === 'equal'
                    ? '精确值'
                    : '下限'
            "
            :list="field(r.key).kind === 'text' ? r.key : undefined"
          />
          <template v-if="['near', 'min', 'max', 'between', 'cover'].includes(r.op)">
            <span>{{ r.op === 'near' ? '±' : '至' }}</span><input
              v-model="r.b"
              :placeholder="r.op === 'near' ? '允许偏差' : '上限'"
            />
          </template>
        </template>
      </div>
      <template v-if="rank"
        ><label class="inline"><input type="checkbox" v-model="r.hard" /> 必须</label>
        <label class="inline"
          >权重<select aria-label="权重" v-model="r.weight">
            <option v-for="i in 10" :value="i">{{ i }}</option>
          </select></label
        ></template
      >
      <button title="移除此条件" class="icon" @click="items.splice(i, 1)"><X /></button>
    </div>
    <div class="row">
      <button class="link" @click="add"><Plus />添加条件</button
      ><span class="muted small">数值范围可只填一端，包含边界</span><slot />
    </div>
  </div>
</template>
