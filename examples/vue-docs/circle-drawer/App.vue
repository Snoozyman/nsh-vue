<script setup>
import { Canvas, Text, View } from 'nsh'
import { Button, Slider } from 'nsh/base'
import { ref, shallowReactive, toRaw } from 'vue'

const history = shallowReactive([[]])
const index = ref(0)
const circles = ref([])
const selected = ref()
const adjusting = ref(false)

// PORT: a press says where it landed in the view as `position`, not `clientX`/`clientY`
function onClick({ position: { x, y } }) {
  if (adjusting.value) {
    adjusting.value = false
    selected.value = null
    push()
    return
  }

  selected.value = [...circles.value].reverse().find(({ cx, cy, r }) => {
    const dx = cx - x
    const dy = cy - y
    return Math.sqrt(dx * dx + dy * dy) <= r
  })

  if (!selected.value) {
    circles.value.push({
      cx: x,
      cy: y,
      r: 50
    })
    push()
  }
}

function adjust(circle) {
  selected.value = circle
  adjusting.value = true
}

// PORT: the canvas's circles hear no events of their own: a right click on
// the canvas finds the circle under it, as onClick does, to adjust it
function onContextMenu({ position: { x, y } }) {
  const circle = [...circles.value].reverse().find(({ cx, cy, r }) => {
    const dx = cx - x
    const dy = cy - y
    return Math.sqrt(dx * dx + dy * dy) <= r
  })
  if (circle) adjust(circle)
}

function push() {
  history.length = ++index.value
  history.push(clone(circles.value))
  console.log(toRaw(history))
}

function undo() {
  circles.value = clone(history[--index.value])
}

function redo() {
  circles.value = clone(history[++index.value])
}

function clone(circles) {
  return circles.map((c) => ({ ...c }))
}

// PORT: SVG's <circle v-for> is drawn on NSH's Canvas, with the style.css
// colors; the canvas draws again when a circle, or the selected one, changes
function draw(cx) {
  for (const circle of circles.value) {
    cx.beginPath()
    cx.arc(circle.cx, circle.cy, circle.r, 0, Math.PI * 2)
    cx.fillStyle = circle === selected.value ? '#ccc' : '#fff'
    cx.fill()
    cx.strokeStyle = '#000'
    cx.stroke()
  }
}
</script>

<template>
<View class="gap-2 p-4">
<View class="flex-row justify-center gap-1.5">
  <Button @press="undo" :disabled="index <= 0"><Text>Undo</Text></Button>
  <Button @press="redo" :disabled="index >= history.length - 1"><Text>Redo</Text></Button>
</View>

<!-- PORT: <svg @click> is a View that hears presses, with the Canvas drawing in it;
     @contextmenu.prevent on each circle is @press.right (NSH's @context-menu) on it -->
<View testID="canvas" class="h-[500px] overflow-hidden rounded-md bg-muted" @press="onClick" @press.right="onContextMenu">
  <Canvas class="absolute inset-0" :draw="draw" />
  <!-- PORT: <foreignObject y="40%"><p class="tip"> is a Text over the canvas -->
  <Text class="absolute top-[40%] w-full px-12 text-center text-muted-foreground">
    Click on the canvas to draw a circle. Click on a circle to select it.
    Right-click on the canvas to adjust the radius of the selected circle.
  </Text>

  <View v-if="adjusting" class="absolute left-[50%] top-[50%] -ml-[175px] -mt-[50px] h-[100px] w-[350px] items-center justify-center gap-2 rounded-sm bg-popover px-5 py-1.5 shadow-lg" @press.stop>
    <Text class="text-popover-foreground">Adjust radius of circle at ({{ selected.cx }}, {{ selected.cy }})</Text>
    <Slider v-model="selected.r" :min="1" :max="300" class="w-[200px]" accessibilityLabel="Radius" trackClass="h-6 justify-center" indicatorClass="h-1.5 rounded-full bg-muted" rangeClass="rounded-full bg-primary" thumbClass="size-4 rounded-full border border-primary bg-background" />
  </View>
</View>
</View>
</template>
