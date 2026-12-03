<script setup>
import { Text } from 'nsh'

const props = defineProps({
  todo: Object
})
</script>

<template>
<Text>{{ todo.text }}</Text>
</template>
