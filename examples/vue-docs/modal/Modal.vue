<script setup>
import { Text, View } from 'nsh'
import { Button } from 'nsh/base'

const props = defineProps({
  show: Boolean
})
</script>

<template>
  <!-- PORT: name="modal"'s CSS classes are NSH motions: the mask fades
       (opacity over 0.3s), and the container's scale(1.1) is played on the
       mask with it. -->
  <Transition :enter="{ duration: 300, keyframes: { opacity: [0, 1], scale: [1.1, 1] } }" :leave="{ duration: 300, keyframes: { opacity: [1, 0], scale: [1, 1.1] } }">
    <!-- PORT: the <style> block's rules are classes: .modal-mask's
         `position: fixed` covering the page is `fixed inset-0`, as in CSS. -->
    <View v-if="show" class="fixed inset-0 items-center justify-center bg-black/50">
      <View class="w-[300px] gap-4 rounded-sm bg-white px-[30px] py-5 shadow-lg">
        <View>
          <slot name="header"><Text class="text-black">default header</Text></slot>
        </View>

        <View>
          <slot name="body"><Text class="text-black">default body</Text></slot>
        </View>

        <View class="flex-row items-center justify-between">
          <slot name="footer">
            <Text class="text-black">default footer</Text>
            <Button class="rounded-sm border border-neutral-400 bg-neutral-100 px-3 py-1" @press="$emit('close')"><Text class="text-black">OK</Text></Button>
          </slot>
        </View>
      </View>
    </View>
  </Transition>
</template>
