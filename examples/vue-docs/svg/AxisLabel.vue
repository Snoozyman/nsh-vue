<script setup>
import { Text } from 'nsh'
import { computed } from 'vue'
import { valueToPoint } from './util.js'

const props = defineProps({
  stat: Object,
  index: Number,
  total: Number
})

const point = computed(() =>
  valueToPoint(+props.stat.value + 10, props.index, props.total)
)
</script>

<template>
<!-- PORT: SVG's <text :x :y> is a Text placed over the graph, its baseline about at y -->
<Text class="absolute text-xs text-muted-foreground" :style="{ left: point.x, top: point.y - 12 }">{{stat.label}}</Text>
</template>
