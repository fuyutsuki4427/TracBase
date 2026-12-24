<script setup lang="ts">
import { groups, fields, title, allKeys } from './state'
const model = defineModel<string[]>({ required: true })
function change(g: string) {
  const keys = fields.filter((f) => f.group === g).map((f) => f.key)
  model.value = keys.every((k) => model.value.includes(k))
    ? model.value.filter((k) => !keys.includes(k))
    : allKeys.filter((k) => model.value.includes(k) || keys.includes(k))
}
</script>
<template>
  <div class="row">
    <b>选择参数 · {{ model.length }}</b>
    <div class="grow" />
    <button class="link" @click="model = [...allKeys]">全选</button
    ><button class="link" @click="model = ['name']">仅机型</button>
  </div>
  <div v-for="g in groups" class="fieldgroup">
    <button :disabled="g === '基础信息'" class="link" @click="change(g)">{{ g }}</button><label
      class="inline"
      v-for="f in fields.filter((f) => f.group === g)"
      ><input type="checkbox" v-model="model" :value="f.key" :disabled="f.key === 'name'" />{{
        title(f)
      }}</label
    >
  </div>
</template>
