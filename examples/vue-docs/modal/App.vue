<!--
Modal component with customizable slots and CSS transitions.
-->

<script setup>
import { Text } from 'nsh'
import { Button } from 'nsh/base'
import Modal from './Modal.vue'
import { ref } from 'vue'

const showModal = ref(false)
</script>

<template>
  <!-- PORT: id="show-modal" is a testID -->
  <Button testID="show-modal" @press="showModal = true"><Text>Show Modal</Text></Button>

  <Teleport to="body">
    <!-- use the modal component, pass in the prop -->
    <modal :show="showModal" @close="showModal = false">
      <template #header>
        <!-- PORT: <h3> is a Text styled as one -->
        <Text class="text-lg font-semibold text-[#42b983]">Custom Header</Text>
      </template>
    </modal>
  </Teleport>
</template>
