<script setup lang="ts">
import type { EffectivePermission } from '~/types/identity'
import type { NavSection } from '~/types/navigation'

/**
 * Layout du back-office — navigation latérale, fil d'Ariane, sélecteur
 * d'événement.
 *
 * RÈGLE MÉTIER N° 8 : un administrateur peut n'avoir accès qu'à un seul
 * événement. Le sélecteur d'édition n'est pas un confort : il matérialise le
 * périmètre d'administration qui filtre toutes les listes de cette section.
 * Le filtrage lui-même appartient à l'API — une URL forgée à la main ne doit
 * rien laisser filtrer de plus.
 *
 * A0.4 — la navigation latérale, le fil d'Ariane, le sélecteur de langue et la
 * bascule de thème sont devenus des composants d'interface (`UiSideNav`,
 * `UiBreadcrumb`, `UiLocaleSwitch`, `UiThemeToggle`). Les trois pictogrammes de
 * thème étaient dupliqués depuis le layout public ; c'est cette duplication que
 * la note du prompt annonçait de résorber.
 *
 * A6 — LE SÉLECTEUR D'ÉVÉNEMENT A QUITTÉ LA NAVIGATION LATÉRALE pour la tête de
 * page (`AdminEventScope`, posé juste au-dessus du contenu). Sur écran étroit, la
 * navigation latérale est un tiroir qu'il faut ouvrir : le périmètre d'un écran
 * ne peut pas être caché derrière un bouton, c'est le sujet de tout ce qu'on lit
 * en dessous. Le layout le pose une fois pour tous les écrans du back-office,
 * plutôt que chaque page à sa manière.
 *
 * CHAQUE ENTRÉE PORTE SON ICÔNE — le guide en dessine une par ligne, et la
 * colonne n'en avait aucune : douze libellés de même graisse, de même longueur,
 * ne se distinguent qu'à la lecture. Les pictogrammes reprennent ceux du guide,
 * dont le calendrier pour les événements et l'horloge pour la programmation.
 *
 * UNE ENTRÉE PEUT EXIGER L'UNE DE PLUSIEURS PERMISSIONS GLOBALES — c'est le cas
 * de celles de Guide Négo. Elles sont lues ICI, une fois, et non page par page : un
 * menu qui afficherait une entrée pour la faire refuser ensuite dirait à un
 * administrateur d'édition qu'il existe quelque chose qu'il ne peut pas voir
 * (SC-008). Une section dont aucune entrée ne paraît disparaît : un expert ne
 * voit de Guide Négo que ses documents, un administrateur d'édition rien.
 *
 * LE COMPTE CONNECTÉ VIT AU PIED DE LA COLONNE, avec la déconnexion. L'en-tête du
 * back-office n'en portait aucune trace : pour se déconnecter, il fallait repasser
 * par le site public. Et savoir SOUS QUEL COMPTE on arbitre n'est pas un confort
 * quand le périmètre d'administration décide de ce que la page montre (règle
 * métier n° 8).
 */

const { t } = useI18n()
const localePath = useLocalePath()
const route = useRoute()
const api = useApi()
const adminScope = useAdminScopeStore()
const auth = useAuthStore()
const features = useFeatureStore()
const isMaintenanceOn = computed(() => features.isEnabled(PLATFORM_MAINTENANCE_FLAG))
// La fenêtre de rédaction d'un courriel, ouverte d'ici, de l'historique ou d'un brouillon.
const mailComposer = useMailComposerStore()
// « Envoi parti », « Problème sur l'envoi », où qu'on soit dans le back-office.
useMailingNotices()

// SANS `await` : la garde d'accès du back-office a déjà résolu la session, cette
// lecture ne coûte donc aucun appel de plus — mais le layout ne doit pas retarder
// le rendu pour un pied de colonne.
void auth.ensureLoaded()

async function signOut(): Promise<void> {
  await auth.signOut()
  await navigateTo(localePath('/'))
}

const WEBINARS_PATH = '/admin/webinaires'

const sections: NavSection[] = [
  {
    labelKey: 'nav.admin.sections.programme',
    items: [
      { labelKey: 'nav.admin.dashboard', to: '/admin', icon: 'grid' },
      { labelKey: 'nav.admin.proposals', to: '/admin/propositions', icon: 'inbox' },
      { labelKey: 'nav.admin.schedule', to: '/admin/programmation', icon: 'clock' },
    ],
  },
  {
    labelKey: 'nav.admin.sections.referential',
    items: [
      { labelKey: 'nav.admin.events', to: '/admin/evenements', icon: 'calendar' },
      { labelKey: 'nav.admin.organizations', to: '/admin/organisations', icon: 'building' },
      { labelKey: 'nav.admin.users', to: '/admin/utilisateurs', icon: 'users' },
      { labelKey: 'nav.admin.showcase', to: '/admin/vitrine', icon: 'monitor' },
    ],
  },
  {
    // Guide Négo a sa propre section, et non une entrée dans « Exploitation » :
    // ces écrans commandent une AUTRE application, sur la portée GLOBALE. Les
    // mêler aux messages d'incident du site ferait croire qu'ils partagent son
    // périmètre.
    labelKey: 'nav.admin.sections.guideNego',
    items: [
      {
        labelKey: 'nav.admin.negotiationCodes',
        to: '/admin/negociations/codes',
        icon: 'lock',
        permissions: ['negotiation.space.manage'],
      },
      {
        labelKey: 'nav.admin.negotiationRequests',
        to: '/admin/negociations/demandes',
        icon: 'inbox',
        permissions: ['negotiation.space.manage'],
      },
      {
        labelKey: 'nav.admin.negotiationAdmission',
        to: '/admin/negociations/admission',
        icon: 'sliders',
        permissions: ['negotiation.space.manage'],
      },
      {
        labelKey: 'nav.admin.negotiationDocuments',
        to: '/admin/negociations/documents',
        icon: 'document',
        permissions: ['negotiation.document.publish', 'negotiation.correction.post'],
      },
      {
        labelKey: 'nav.admin.negotiationFaq',
        to: '/admin/negociations/faq',
        icon: 'info',
        permissions: ['negotiation.knowledge.publish', 'negotiation.knowledge.review'],
      },
      {
        labelKey: 'nav.admin.negotiationGlossary',
        to: '/admin/negociations/lexique',
        icon: 'list',
        permissions: ['negotiation.knowledge.publish', 'negotiation.knowledge.review'],
      },
      {
        labelKey: 'nav.admin.negotiationPathway',
        to: '/admin/negociations/parcours',
        icon: 'list-ordered',
        permissions: ['negotiation.knowledge.publish', 'negotiation.knowledge.review'],
      },
      {
        labelKey: 'admin.negociations.file.nav',
        to: '/admin/negociations/file',
        icon: 'shield-check',
        permissions: ['negotiation.knowledge.review'],
      },
      {
        labelKey: 'nav.admin.negotiationImport',
        to: '/admin/negociations/import',
        icon: 'refresh',
        permissions: ['negotiation.space.manage'],
      },
      {
        labelKey: 'nav.admin.negotiationAgenda',
        to: '/admin/negociations/ordre-du-jour',
        icon: 'list',
        permissions: ['negotiation.space.manage'],
      },
      {
        labelKey: 'nav.admin.negotiationMeetings',
        to: '/admin/negociations/reunions',
        icon: 'calendar',
        permissions: ['negotiation.meeting.manage'],
      },
    ],
  },
  {
    labelKey: 'nav.admin.sections.operations',
    items: [
      { labelKey: 'nav.admin.regie', to: '/admin/regie', icon: 'video' },
      { labelKey: 'nav.admin.webinars', to: WEBINARS_PATH, icon: 'monitor', permissions: ['event.webinar.manage'] },
      { labelKey: 'nav.admin.incidents', to: '/admin/incidents', icon: 'broadcast' },
      { labelKey: 'nav.admin.mailings', to: '/admin/courriels', icon: 'mail' },
      {
        labelKey: 'nav.admin.journal',
        to: '/admin/journal',
        icon: 'list',
        permissions: ['identity.platform.journal'],
      },
      { labelKey: 'nav.admin.settings', to: '/admin/parametres', icon: 'sliders' },
    ],
  },
]

const isSidebarOpen = ref(false)
const sidebar = useAdminSidebar()
watch(() => route.fullPath, () => (isSidebarOpen.value = false))

// Le fil d'Ariane est déclaré par chaque page (`definePageMeta({ breadcrumb })`).
// Le layout n'en invente aucun : mieux vaut pas de fil qu'un fil faux.
const breadcrumb = computed(() => route.meta.breadcrumb ?? [])

// Le périmètre est chargé ICI, une fois pour tous les écrans du back-office :
// le sélecteur en a besoin avant que la page ait fini de se rendre, et chaque
// écran le rechargerait sinon pour son propre compte.
await adminScope.ensureLoaded()

// Les permissions effectives, pour les entrées qui en exigent une. Lues APRÈS
// le périmètre, qui a déjà résolu la session : `auth.person` est donc connu.
const { data: granted } = await useAsyncData<EffectivePermission[]>(
  'admin-nav-permissions',
  async () => (auth.person ? api.identity.permissions(auth.person.id) : []),
  { default: () => [] },
)

/**
 * Sans identifiant d'édition, `hasPermission` n'accepte qu'une attribution `global` : la garde de l'API.
 * La portée `webinars` est aussi un ensemble sans cible : elle ouvre l'entrée qui la demande.
 */
const grants = (code: string): boolean =>
  hasPermission(granted.value, code) ||
  granted.value.some((entry) => entry.permission_code === code && entry.scope_type === 'webinars')

// Le responsable des webinaires ne voit que leur rubrique : ni COP, ni sélecteur d'édition.
const webinarsOnly = computed(() => isWebinarsOnly(granted.value))

const sectionsVisibles = computed(() =>
  sections
    .map((section) => ({
      ...section,
      items: section.items.filter(
        (item) =>
          (!webinarsOnly.value || item.to === WEBINARS_PATH) &&
          (!item.permissions || item.permissions.some(grants)),
      ),
    }))
    .filter((section) => section.items.length > 0),
)

const adminHome = computed(() => route.path === localePath('/admin') || route.path === `${localePath('/admin')}/`)
watch(
  [webinarsOnly, adminHome],
  ([only, home]) => {
    if (only && home) void navigateTo(localePath(WEBINARS_PATH), { replace: true })
  },
  { immediate: true },
)
</script>

<template>
  <div class="min-h-screen bg-surface text-text lg:flex">
    <a class="skip-link" href="#contenu-admin">{{ t('common.a11y.skipToContent') }}</a>

    <UiSideNav
      :sections="sectionsVisibles"
      :label="t('nav.admin.sidebar.label')"
      :open="isSidebarOpen"
      :collapsed="sidebar.isCollapsed.value"
      collapsible
      @close="isSidebarOpen = false"
      @toggle-collapsed="sidebar.toggle()"
    >
      <template #brand="{ collapsed }">
        <!-- Le logo mène au tableau de bord — le retour au site public est au
             pied, où on le cherche. -->
        <NuxtLink :to="localePath(webinarsOnly ? WEBINARS_PATH : '/admin')" class="block no-underline">
          <img
            :src="assetUrl('/logos/svg/epavillon-symbole.svg')"
            :alt="t('nav.site.name')"
            class="h-10 w-auto dark:hidden"
            width="42"
            height="40"
          >
          <img
            :src="assetUrl('/logos/svg/epavillon-symbole-inverse.svg')"
            :alt="t('nav.site.name')"
            class="hidden h-10 w-auto dark:block"
            width="42"
            height="40"
          >
          <span
            class="mt-2 block font-display text-xs font-semibold tracking-caps text-text-subtle uppercase"
            :class="collapsed ? 'lg:sr-only' : ''"
          >
            {{ t('nav.admin.title') }}
          </span>
        </NuxtLink>
      </template>

      <template #footer="{ collapsed }">
        <div
          v-if="auth.person"
          class="mb-1 flex items-center gap-3 px-3 py-2"
          :class="collapsed ? 'lg:justify-center lg:px-0' : ''"
          :title="collapsed ? auth.person.display_name : undefined"
        >
          <span
            class="flex size-9 shrink-0 items-center justify-center rounded-full bg-accent-surface font-mono text-xs font-bold text-accent"
            aria-hidden="true"
          >
            {{ initialsOf(auth.person.display_name) }}
          </span>
          <span class="min-w-0 flex-1" :class="collapsed ? 'lg:sr-only' : ''">
            <span class="block truncate text-sm font-semibold text-text">
              {{ auth.person.display_name }}
            </span>
            <span class="block truncate text-xs text-text-subtle">
              {{ auth.person.primary_email }}
            </span>
          </span>
        </div>

        <NuxtLink
          :to="localePath('/')"
          class="group flex min-h-(--target-min) items-center gap-3 rounded-md px-3 text-sm text-text-secondary no-underline transition-colors duration-(--duration-fast) hover:bg-surface-hover hover:text-text"
          :class="collapsed ? 'lg:justify-center lg:px-0' : ''"
          :title="collapsed ? t('nav.admin.backToSite') : undefined"
        >
          <UiIcon
            name="arrow-left"
            size="1.05rem"
            class="shrink-0 text-text-subtle transition-colors duration-(--duration-fast) group-hover:text-text"
          />
          <span :class="collapsed ? 'lg:sr-only' : ''">{{ t('nav.admin.backToSite') }}</span>
        </NuxtLink>

        <button
          v-if="auth.isAuthenticated"
          type="button"
          class="group flex min-h-(--target-min) w-full cursor-pointer items-center gap-3 rounded-md px-3 text-sm text-text-secondary transition-colors duration-(--duration-fast) hover:bg-danger-surface hover:text-danger"
          :class="collapsed ? 'lg:justify-center lg:px-0' : ''"
          :title="collapsed ? t('nav.account.logout') : undefined"
          @click="signOut"
        >
          <UiIcon
            name="log-out"
            size="1.05rem"
            class="shrink-0 text-text-subtle transition-colors duration-(--duration-fast) group-hover:text-danger"
          />
          <span :class="collapsed ? 'lg:sr-only' : ''">{{ t('nav.account.logout') }}</span>
        </button>
      </template>
    </UiSideNav>

    <div class="flex min-w-0 flex-1 flex-col">
      <UiApiOfflineBanner />
    <UiNewVersionNotice />
      <UiMockDataBanner />

      <header
        class="sticky top-0 z-20 flex items-center gap-3 border-b border-border bg-surface-raised px-4 py-3 sm:px-6 lg:min-h-(--admin-header-height)"
      >
        <button
          type="button"
          class="rounded-md border border-border p-2 text-text transition-colors hover:bg-surface-hover lg:hidden"
          :aria-expanded="isSidebarOpen"
          aria-controls="ui-sidenav"
          @click="isSidebarOpen = !isSidebarOpen"
        >
          <span class="sr-only">
            {{ isSidebarOpen ? t('common.a11y.closeMenu') : t('common.a11y.openMenu') }}
          </span>
          <UiIcon :name="isSidebarOpen ? 'close' : 'menu'" size="1.25rem" :stroke-width="1.8" />
        </button>

        <!-- LA PLACE DU FIL EST RÉSERVÉE, QU'IL S'AFFICHE OU NON. `UiBreadcrumb`
             se tait en dessous de trois maillons — un fil à deux n'apprend rien —,
             et le `v-else` qui poussait la langue et le thème à droite ne voyait
             pas ce silence : sur toutes les listes du back-office, dont le fil
             n'a qu'un maillon, les deux commandes se retrouvaient collées au
             bouton de menu, à gauche. -->
        <div class="min-w-0 flex-1">
          <UiBreadcrumb
            v-if="breadcrumb.length"
            :items="breadcrumb"
            :root="{ label: t('nav.admin.title'), to: '/admin' }"
          />
        </div>

        <UiButton
          variant="ghost"
          icon="mail"
          icon-only
          :label="t('nav.admin.writeMail')"
          @click="mailComposer.open()"
        />
        <UiLocaleSwitch class="hidden sm:flex" />
        <UiThemeToggle />
      </header>

      <!-- LE PÉRIMÈTRE, EN TÊTE DE PAGE — règle métier n° 8. Un compte détaché
           sur une seule édition n'y voit qu'un nom : pas de liste déroulante à
           une entrée, rien qui laisse deviner qu'il en existe d'autres. -->
      <AdminEventScope v-if="!webinarsOnly" />

      <!-- Tant que la plateforme est fermée, tout le back-office le rappelle :
           une maintenance oubliée laisse le public devant la page d'attente. -->
      <UiAlert
        v-if="isMaintenanceOn"
        class="mx-4 mt-4 sm:mx-6"
        intent="warning"
        compact
        :message="t('nav.admin.maintenanceOn')"
      />

      <main id="contenu-admin" class="min-w-0 flex-1 px-4 py-6 sm:px-6 sm:py-8">
        <slot />
      </main>

      <ClientOnly>
        <AdminMailingsComposer v-if="mailComposer.isOpen" />
      </ClientOnly>
    </div>

    <!-- L'aide de chaque écran : l'équipe, et les organisations qui suivent un dossier déposé. -->
    <ClientOnly><AssistanceDesk /></ClientOnly>
    <UiToastRegion top="calc(var(--admin-header-height) + var(--space-4))" />
    <AdminIncidentsDeskAlerts />
  </div>
</template>
