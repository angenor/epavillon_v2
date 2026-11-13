<script setup lang="ts">
import type { WebinarCycleRef, WebinarTimelineItem } from '~/types/webinar'

/**
 * LA FRISE DU CYCLE, en haut de chaque séance (maquette, version du 12/11) :
 * une barre, un titre court par carte, la séance ouverte en aplat et centrée.
 * Les séances à venir en pointillé, les prévues sans lien. Elle défile dans son
 * cadre ; les flèches n'apparaissent qu'au pointeur, quand elle déborde.
 */

interface Props {
  cycle: WebinarCycleRef
  items: WebinarTimelineItem[]
  current: string
  now: number | null
}

const props = defineProps<Props>()

const { t } = useI18n()
const { tr } = useI18nText()
const { date, intlLocale } = useDateTime()
// Une occurrence prévue n'a pas de titre : sa date courte (« 31 déc. ») plutôt que le nom du cycle.
const shortDay = (item: WebinarTimelineItem): string =>
  new Intl.DateTimeFormat(intlLocale.value, { day: 'numeric', month: 'short', timeZone: item.timezone }).format(new Date(item.starts_at))
const localePath = useLocalePath()

const NuxtLink = resolveComponent('NuxtLink')

const cycleTo = computed(() => localePath({ name: 'webinar-cycle', params: { cycle: props.cycle.slug } }))

const entries = computed(() => {
  let year = ''
  return props.items.map((item) => {
    const itemYear = dayKeyInZone(item.starts_at, item.timezone).slice(0, 4)
    const separator = itemYear !== year ? itemYear : null
    year = itemYear
    const isCurrent = item.slug === props.current
    const future = props.now === null ? !item.has_replay : Date.parse(item.ends_at) > props.now
    const planned = item.session_id === null
    const label = `${planned ? '' : `${tr(item.title)}, `}${date(item.starts_at, item.timezone)}${future && !isCurrent ? `, ${t('webinar.strip.upcoming')}` : ''}`
    return {
      key: item.session_id ?? item.starts_at,
      separator,
      to: item.slug ? localePath({ name: 'webinar-cycle-session', params: { cycle: props.cycle.slug, session: item.slug } }) : null,
      short: planned ? shortDay(item) : tr(item.short_title),
      label,
      isCurrent,
      future,
      replay: item.has_replay,
    }
  })
})

const list = useTemplateRef<HTMLOListElement>('list')
const overflowing = ref(false)
const atStart = ref(true)
const atEnd = ref(true)
let observer: ResizeObserver | undefined

function sync(): void {
  const el = list.value
  if (!el) return
  overflowing.value = el.scrollWidth > el.clientWidth + 2
  atStart.value = el.scrollLeft <= 2
  atEnd.value = el.scrollLeft + el.clientWidth >= el.scrollWidth - 2
}

function slide(direction: 1 | -1): void {
  const el = list.value
  if (el) el.scrollBy({ left: direction * el.clientWidth * 0.7, behavior: 'smooth' })
}

onMounted(() => {
  const el = list.value
  const current = el?.querySelector<HTMLElement>('[aria-current]')?.parentElement
  if (el && current) el.scrollLeft = current.offsetLeft - el.offsetLeft - el.clientWidth / 2 + current.offsetWidth / 2
  observer = new ResizeObserver(sync)
  if (el) observer.observe(el)
  sync()
})
onBeforeUnmount(() => observer?.disconnect())
</script>

<template>
  <nav class="border-b border-border-subtle bg-surface" :aria-label="t('webinar.strip.label', { cycle: tr(props.cycle.title) })">
    <div class="mx-auto flex h-13 max-w-7xl items-stretch gap-2 px-4 sm:px-6">
      <NuxtLink
        :to="cycleTo"
        class="flex shrink-0 items-center gap-2 border-r border-border-subtle pr-3.5 font-condensed text-[0.95rem] font-bold tracking-[0.04em] text-heading uppercase no-underline hover:text-accent"
      >
        <UiIcon name="refresh" class="text-(--color-day)" :stroke-width="2" />
        <span class="max-sm:sr-only">{{ tr(props.cycle.title) }}</span>
      </NuxtLink>
      <button
        v-show="overflowing"
        type="button"
        class="hidden size-11 shrink-0 cursor-pointer place-items-center self-center rounded-md text-text-secondary hover:bg-surface-hover hover:text-text disabled:cursor-default disabled:opacity-30 lg:grid"
        :disabled="atStart"
        :aria-label="t('webinar.strip.previous')"
        @click="slide(-1)"
      >
        <UiIcon name="arrow-left" />
      </button>
      <ol ref="list" class="strip flex min-w-0 flex-1 snap-x items-center gap-1.5 overflow-x-auto overflow-y-hidden px-1" @scroll.passive="sync">
        <template v-for="entry in entries" :key="entry.key">
          <li v-if="entry.separator" class="year flex shrink-0 items-center px-1 font-condensed text-[0.85rem] font-semibold tracking-[0.05em] text-text-muted" aria-hidden="true">
            {{ entry.separator }}
          </li>
          <li class="flex shrink-0 snap-center">
            <component
              :is="entry.to ? NuxtLink : 'span'"
              :to="entry.to ?? undefined"
              :title="entry.label"
              :aria-current="entry.isCurrent ? 'page' : undefined"
              class="card relative flex h-9 items-center gap-1.5 rounded-md border px-3 text-[0.9rem] whitespace-nowrap no-underline"
              :class="
                entry.isCurrent
                  ? 'border-(--color-day-solid) bg-(--color-day-solid) font-bold text-(--color-day-on-solid)'
                  : entry.future
                    ? 'border-dashed border-border-subtle bg-surface-raised text-text-muted'
                    : 'border-border-subtle bg-surface-raised font-medium text-text-secondary hover:border-border-strong hover:bg-accent-surface hover:text-text'
              "
            >
              <svg v-if="entry.replay" viewBox="0 0 12 14" class="size-3 shrink-0" :class="entry.isCurrent ? '' : 'text-(--color-day)'" fill="currentColor" aria-hidden="true"><path d="M0 0l12 7-12 7z" /></svg>
              <span class="max-w-[26ch] truncate">{{ entry.short }}</span>
              <span class="sr-only">{{ entry.label }}</span>
            </component>
          </li>
        </template>
      </ol>
      <button
        v-show="overflowing"
        type="button"
        class="hidden size-11 shrink-0 cursor-pointer place-items-center self-center rounded-md text-text-secondary hover:bg-surface-hover hover:text-text disabled:cursor-default disabled:opacity-30 lg:grid"
        :disabled="atEnd"
        :aria-label="t('webinar.strip.next')"
        @click="slide(1)"
      >
        <UiIcon name="arrow-right" />
      </button>
    </div>
  </nav>
</template>

<style scoped>
.strip {
  scrollbar-width: none;
  scroll-padding-inline: 0.25rem;
}
.strip::-webkit-scrollbar {
  display: none;
}
/* Cible tactile de 44 px : la carte fait 36 px, sa zone cliquable déborde. */
a.card::before {
  content: "";
  position: absolute;
  inset: -5px 0;
}
.year:not(:first-child)::before {
  content: "";
  width: 1px;
  height: 1rem;
  margin-right: 0.625rem;
  background: var(--color-border);
}
</style>
