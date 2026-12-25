<script setup lang="ts">
// A horizontal bar chart drawn with plain CSS. `rows` is [name, value] pairs; the bar for
// `highlight` is drawn in the brand colour. The numbers also appear in a table on the page.
import { computed } from 'vue'

const props = defineProps<{ title: string; unit: string; rows: [string, number][]; highlight?: string }>()
const sorted = computed(() => [...props.rows].sort((a, b) => b[1] - a[1]))
const max = computed(() => Math.max(...props.rows.map((row) => row[1])))
</script>

<template>
  <figure class="bench">
    <figcaption>{{ title }} <span>{{ unit }}</span></figcaption>
    <div v-for="[name, value] in sorted" :key="name" class="row" :class="{ hit: name === (highlight ?? 'TagCache') }">
      <span class="name">{{ name }}</span>
      <span class="track"><span class="bar" :style="{ width: (value / max) * 100 + '%' }" /></span>
      <span class="value">{{ value.toLocaleString('en-US') }}</span>
    </div>
  </figure>
</template>

<style scoped>
.bench { margin: 20px 0 28px; padding: 18px 20px; border: 1px solid var(--vp-c-divider); border-radius: 14px; background: var(--vp-c-bg-soft); }
figcaption { font-family: var(--tc-font-display); font-weight: 600; margin-bottom: 12px; }
figcaption span { font-family: var(--vp-font-family-mono); font-size: 12px; font-weight: 400; color: var(--vp-c-text-2); margin-left: 6px; }
.row { display: grid; grid-template-columns: 92px 1fr 64px; align-items: center; gap: 12px; font-size: 13px; line-height: 26px; }
.name { color: var(--vp-c-text-2); }
.track { height: 10px; border-radius: 999px; background: var(--vp-c-default-soft); overflow: hidden; }
.bar { display: block; height: 100%; border-radius: 999px; background: var(--vp-c-text-3); }
.value { font-family: var(--vp-font-family-mono); text-align: right; color: var(--vp-c-text-2); }
.hit .name, .hit .value { color: var(--vp-c-brand-1); font-weight: 600; }
.hit .bar { background: linear-gradient(90deg, var(--vp-c-brand-3), var(--vp-c-brand-1)); }
</style>
