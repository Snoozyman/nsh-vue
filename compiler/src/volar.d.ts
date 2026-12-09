// The Vue an editor's Vue language server (Volar) types `.vue` files with:
// nsh-vue's API, and the type-only names Volar's generated code takes from
// its `vueCompilerOptions.lib` (here `nsh-vue/volar`). There is no Vue at
// run time: the compiled `.tsx` files import `nsh-vue`.
export * from "nsh-vue";
import type { ComputedRef, Ref } from "nsh-vue";

export type PropType<T> = { (): T } | { new (...args: never[]): T };

type InferType<C> = C extends StringConstructor
  ? string
  : C extends NumberConstructor
    ? number
    : C extends BooleanConstructor
      ? boolean
      : C extends ArrayConstructor
        ? unknown[]
        : C extends ObjectConstructor
          ? Record<string, any>
          : C extends FunctionConstructor
            ? (...args: any[]) => any
            : C extends PropType<infer T>
              ? T
              : any;

export type ExtractPropTypes<O> = {
  [K in keyof O]: O[K] extends { type: infer T } ? InferType<T> : InferType<O[K]>;
};
export type ExtractPublicPropTypes<O> = ExtractPropTypes<O>;

export type ShallowRef<T = any> = Ref<T>;
export type ShallowUnwrapRef<T> = {
  [K in keyof T]: T[K] extends Ref<infer V> | ComputedRef<infer V> ? V : T[K];
};

export interface PublicProps {}
export interface VNodeProps {}
export interface AllowedComponentProps {}
export interface ComponentCustomProps {}
export interface VNode {}
export interface ComponentPublicInstance {
  $attrs: Record<string, unknown>;
  $slots: Record<string, unknown>;
  $props: Record<string, unknown>;
  $emit: (event: string, ...args: any[]) => void;
}
export interface GlobalComponents {}
export interface GlobalDirectives {}
export interface ObjectDirective {}
export const Transition: unknown;
export const TransitionGroup: unknown;
export const KeepAlive: unknown;
export const Suspense: unknown;
export const Teleport: unknown;

export function defineComponent<T>(options: T): T;

// The `<script setup>` macros, which the compiler replaces.
export function defineProps<T>(): Readonly<T>;
export function defineProps<K extends string>(names: K[]): Readonly<Record<K, any>>;
export function defineProps<O extends Record<string, unknown>>(options: O): Readonly<ExtractPropTypes<O>>;
export function withDefaults<T, D extends Partial<T>>(
  props: T,
  defaults: D,
): Readonly<Omit<T, keyof D> & Required<Pick<T, keyof D & keyof T>>>;
export function defineEmits<T>(): T extends (...args: any[]) => any
  ? T
  : <K extends keyof T & string>(event: K, ...args: T[K] extends any[] ? T[K] : any[]) => void;
export function defineEmits<K extends string>(names: K[]): (event: K, ...args: any[]) => void;
export function defineEmits<O extends Record<string, unknown>>(
  options: O,
): (event: keyof O & string, ...args: any[]) => void;
export function defineModel<T>(options?: { default?: T; required?: boolean }): Ref<T>;
export function defineModel<T>(name: string, options?: { default?: T; required?: boolean }): Ref<T>;
export function defineExpose<T>(exposed?: T): void;
export function defineSlots<T>(): T;
export function defineOptions(options: Record<string, unknown>): void;
