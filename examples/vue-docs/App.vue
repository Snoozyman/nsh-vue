<script setup lang="ts">
import { Scroll, Text, View } from "nsh";
import { Tab, Tabs } from "nsh/base";
import { Window } from "nsh/desktop";
import { ref } from "vue";
import AttributeBindings from "./attribute-bindings/App.vue";
import CircleDrawer from "./circle-drawer/App.vue";
import Cells from "./cells/App.vue";
import ConditionalsAndLoops from "./conditionals-and-loops/App.vue";
import Counter from "./counter/App.vue";
import Crud from "./crud/App.vue";
import FetchingData from "./fetching-data/App.vue";
import FlightBooker from "./flight-booker/App.vue";
import FormBindings from "./form-bindings/App.vue";
import Grid from "./grid/App.vue";
import HandlingInput from "./handling-input/App.vue";
import HelloWorld from "./hello-world/App.vue";
import ListTransition from "./list-transition/App.vue";
import Markdown from "./markdown/App.vue";
import Modal from "./modal/App.vue";
import SimpleComponent from "./simple-component/App.vue";
import Svg from "./svg/App.vue";
import TemperatureConverter from "./temperature-converter/App.vue";
import Timer from "./timer/App.vue";
import Tree from "./tree/App.vue";

/** In the order of vuejs.org/examples. */
const examples = [
  { name: "Hello World", App: HelloWorld },
  { name: "Handling User Input", App: HandlingInput },
  { name: "Attribute Bindings", App: AttributeBindings },
  { name: "Conditionals and Loops", App: ConditionalsAndLoops },
  { name: "Form Bindings", App: FormBindings },
  { name: "Simple Component", App: SimpleComponent },
  { name: "Markdown Editor", App: Markdown },
  { name: "Fetching Data", App: FetchingData },
  { name: "Grid", App: Grid },
  { name: "Tree View", App: Tree },
  { name: "SVG Graph", App: Svg },
  { name: "Modal with Transitions", App: Modal },
  { name: "List with Transitions", App: ListTransition },
  { name: "Counter", App: Counter },
  { name: "Temperature Converter", App: TemperatureConverter },
  { name: "Flight Booker", App: FlightBooker },
  { name: "Timer", App: Timer },
  { name: "CRUD", App: Crud },
  { name: "Circle Drawer", App: CircleDrawer },
  { name: "Cells", App: Cells },
];
const current = ref(0);
</script>

<!-- The examples in one window: pick one in the list, and it shows beside it.
     nsh-vue compiles this file to App.tsx, the app's entry. A test opens one
     example alone through .nsh-vue/mount.tsx (see examples.test.ts). -->
<template>
  <Window id="main" title="Vue's examples on NSH">
    <View class="flex-1 flex-row bg-background text-foreground">
      <Scroll class="w-60 border-r border-border">
        <Tabs orientation="vertical" accessibilityLabel="Examples" class="gap-0.5 p-2" indicatorClass="inset-x-0 rounded-md bg-muted">
          <Tab v-for="(example, i) in examples" :key="example.name" :selected="current === i" class="rounded-md px-3 py-2" @press="current = i">
            <Text :class="current === i ? 'font-medium' : 'text-muted-foreground'">{{ example.name }}</Text>
          </Tab>
        </Tabs>
      </Scroll>
      <Scroll class="flex-1">
        <component :is="examples[current].App" />
      </Scroll>
    </View>
  </Window>
</template>
