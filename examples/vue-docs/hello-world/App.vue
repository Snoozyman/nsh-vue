<script setup>
import { Text } from 'nsh'
import { ref } from 'vue'

// A "ref" is a reactive data source that stores a value.
const message = ref('Hello World!')
</script>

<template>
<Text class="text-2xl font-semibold text-foreground">{{ message }}</Text>
</template>
