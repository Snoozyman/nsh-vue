<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref, computed } from 'vue'

const props = defineProps({
  model: Object
})

const isOpen = ref(false)
const isFolder = computed(() => {
  return props.model.children && props.model.children.length
})

function toggle() {
  isOpen.value = !isOpen.value
}

function changeType() {
  if (!isFolder.value) {
    props.model.children = []
    addChild()
    isOpen.value = true
  }
}

function addChild() {
  props.model.children.push({ name: 'new stuff' })
}
</script>

<template>
<View>
  <!-- PORT: a div with @click/@dblclick becomes a Button; NSH has no double press, so changeType is not wired -->
  <Button
    @press="toggle">
    <Text :class="{ 'font-semibold': isFolder }">{{ model.name }}<Text v-if="isFolder"> [{{ isOpen ? '-' : '+' }}]</Text></Text>
  </Button>
  <!-- PORT: v-show="isOpen" joins the v-if (NSH has no v-show) -->
  <View class="pl-4" v-if="isFolder && isOpen">
    <TreeItem
      class="item"
      v-for="model in model.children"
      :model="model">
    </TreeItem>
    <Button @press="addChild"><Text>+</Text></Button>
  </View>
</View>
</template>
