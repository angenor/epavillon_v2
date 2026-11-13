<script setup lang="ts">
import type { CycleMark } from '~/types/admin-webinars'

/** Une case du tableau des personnes du cycle : la forme dit l'état autant que la couleur. */
const props = defineProps<{ mark: CycleMark }>()
const { t } = useI18n()

const SHAPES: Record<CycleMark, string> = {
  present: 'size-3.5 rounded-[3px] bg-success-solid',
  absent: 'size-3.5 rounded-[3px] border-[1.5px] border-text-secondary',
  unknown: 'mark-hatch size-3.5 rounded-[3px] border-[1.5px] border-warning text-warning',
  upcoming: 'size-3.5 rounded-[3px] border-[1.5px] border-dashed border-info',
  none: 'h-0.5 w-2.5 bg-border',
}
</script>

<template>
  <span
    class="inline-block align-middle"
    :class="SHAPES[props.mark]"
    role="img"
    :aria-label="t(`admin.webinars.space.people.marks.${props.mark}`)"
    :title="t(`admin.webinars.space.people.marks.${props.mark}`)"
  />
</template>

<style scoped>
.mark-hatch {
  background-image: repeating-linear-gradient(135deg, currentColor 0 1.5px, transparent 1.5px 4px);
}
</style>
