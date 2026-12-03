<script setup>
import { Text, View } from 'nsh'
import { NumberInput } from 'nsh/base'
import { ref } from 'vue'

const c = ref(0)
const f = ref(32)

// PORT: DOM's e.target.value is NSH's e.value
function setC(e, v = +e.value) {
  c.value = v
  f.value = v * (9 / 5) + 32
}

function setF(e, v = +e.value) {
  f.value = v
  c.value = (v - 32) * (5 / 9)
}
</script>

<template>
<View class="flex-row items-center gap-2 p-4">
<NumberInput :value="c" @change="setC" /><Text>Celsius =</Text>
<NumberInput :value="f" @change="setF" /><Text>Fahrenheit</Text>
</View>
</template>
