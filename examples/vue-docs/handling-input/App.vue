<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'
import { ref } from 'vue'

const message = ref('Hello World!')

function reverseMessage() {
  // Access/mutate the value of a ref via
  // its .value property.
  message.value = message.value.split('').reverse().join('')
}

function notify() {
  alert('navigation was prevented.')
}
</script>

<template>
<View class="gap-2 p-4">
<Text class="text-2xl font-semibold text-foreground">{{ message }}</Text>
<Button @press="reverseMessage"><Text>Reverse Message</Text></Button>
<Button @press="message += '!'"><Text>Append "!"</Text></Button>
<!-- PORT: <a href @click.prevent> has no NSH form; a Button calls notify -->
<Button @press="notify"><Text>A link with e.preventDefault()</Text></Button>
</View>
</template>
