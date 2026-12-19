<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";
import RouteWatcher from "./RouteWatcher.vue";
import { useRoute, useRouter } from "vue-router";

const props = defineProps<{ id: string }>();
const route = useRoute();
const router = useRouter();
const likes = ref(0);
</script>

<template>
  <View class="gap-1 p-3">
    <Text>User {{ props.id }} (route {{ route.params.id }})</Text>
    <RouteWatcher />
    <Text>Likes {{ props.id }}: {{ likes }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="likes++"><Text>Like {{ props.id }}</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="router.push(`/users/${Number(props.id) + 1}?from=${props.id}`)"><Text>Next user</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="router.back()"><Text>Back home</Text></Button>
  </View>
</template>
