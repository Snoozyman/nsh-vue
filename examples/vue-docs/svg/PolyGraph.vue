<script setup>
import { Canvas, Path2D, View } from 'nsh'
import AxisLabel from './AxisLabel.vue'
import { computed } from 'vue'
import { valueToPoint } from './util.js'

const props = defineProps({
  stats: Array
})

const points = computed(() => {
  const total = props.stats.length
  return props.stats
    .map((stat, i) => {
      const { x, y } = valueToPoint(stat.value, i, total)
      return `${x},${y}`
    })
    .join(' ')
})

// PORT: SVG's <polygon :points> and <circle> are drawn on NSH's Canvas, with
// the style.css colors. `points` is an SVG path's list of points as it is, so
// Path2D reads it; the canvas draws again when `points` changes.
function draw(cx) {
  cx.globalAlpha = 0.75
  cx.fillStyle = '#42b983'
  cx.fill(new Path2D(`M ${points.value} Z`))
  cx.globalAlpha = 1
  cx.beginPath()
  cx.arc(100, 100, 80, 0, Math.PI * 2)
  cx.strokeStyle = '#999'
  cx.stroke()
}
</script>

<template>
<!-- PORT: <svg width="200" height="200"><g> is a View of that size: the Canvas draws in it, the labels sit over it -->
<View style="width: 200px; height: 200px">
  <Canvas class="absolute inset-0" :draw="draw" />
  <AxisLabel
    v-for="(stat, index) in stats"
    :stat="stat"
    :index="index"
    :total="stats.length"
  />
</View>
</template>
