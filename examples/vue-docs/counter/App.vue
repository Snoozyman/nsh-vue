<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref } from 'vue'

const count = ref(0)
</script>

<template>
<View class="gap-2 p-4">
<Text>{{ count }}</Text>
<Button @press="count++"><Text>Count</Text></Button>
</View>
</template>
