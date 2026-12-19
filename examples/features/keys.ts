import type { InjectionKey, Ref } from "nsh-vue";

/** What `Tabs` provides its `Tab`s: which one is selected, and how to select one. */
export interface TabsContext {
  selected: Ref<string>;
  select(title: string): void;
}

export const tabsKey: InjectionKey<TabsContext | null> = Symbol("tabs");
