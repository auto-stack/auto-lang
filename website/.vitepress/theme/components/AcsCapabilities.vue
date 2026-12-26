<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useData } from 'vitepress'
import { ACS_CATALOG, type CatalogCapabilityItem, type CatalogMatrixRow, type CatalogVersionBundle } from '../data/acs-catalog.generated'

const { lang } = useData()
const zh = computed(() => lang.value.startsWith('zh'))
const prefix = computed(() => (zh.value ? '/zh' : ''))

const selectedVersion = ref<string>(ACS_CATALOG.default_version)
const selectedPlatform = ref<string>('all')
const selectedCategory = ref<string>('all')
const selectedCap = ref<string>('')
const searchQuery = ref<string>('')
const unknownVersion = ref<string>('')

const versionsByKey = computed(() => {
  const map = new Map<string, CatalogVersionBundle>()
  for (const v of ACS_CATALOG.versions) map.set(v.version, v)
  return map
})

const activeBundle = computed<CatalogVersionBundle>(() => {
  return versionsByKey.value.get(selectedVersion.value) ?? ACS_CATALOG.versions[0]
})

const platformOptions = computed(() => {
  const seen = new Set<string>()
  const out: { value: string; label: string }[] = []
  for (const t of activeBundle.value.targets) {
    const val = `${t.target_os}/${t.target_arch}`
    if (!seen.has(val)) {
      seen.add(val)
      out.push({ value: val, label: `${t.target_os}/${t.target_arch} (${t.host})` })
    }
  }
  return out
})

const categoryOptions = computed(() => {
  return Array.from(new Set(activeBundle.value.items.map((i) => i.category))).sort()
})

const featuredUseCases = computed(() => {
  const list: { capability_key: string; title: string; use_case: string }[] = []
  for (const item of activeBundle.value.items) {
    for (const uc of item.use_cases) {
      list.push({
        capability_key: item.capability_key,
        title: zh.value ? item.display_name.zh : item.display_name.en,
        use_case: zh.value ? uc.zh : uc.en,
      })
    }
  }
  return list
})

const unknownCapability = computed(() => {
  if (!selectedCap.value) return ''
  const exists = activeBundle.value.items.some((i) => i.capability_key === selectedCap.value)
  return exists ? '' : selectedCap.value
})

function rowMatchesPlatform(row: CatalogMatrixRow, platform: string): boolean {
  if (platform === 'all') return true
  return `${row.target_os}/${row.target_arch}` === platform
}

const filteredItems = computed<CatalogCapabilityItem[]>(() => {
  const q = searchQuery.value.trim().toLowerCase()
  return activeBundle.value.items.filter((item) => {
    if (selectedCap.value && !unknownCapability.value && item.capability_key !== selectedCap.value) {
      return false
    }
    if (selectedCategory.value !== 'all' && item.category !== selectedCategory.value) {
      return false
    }
    if (selectedPlatform.value !== 'all') {
      const hasPlatform = item.matrix.some((r) => rowMatchesPlatform(r, selectedPlatform.value))
      if (!hasPlatform) return false
    }
    if (q) {
      const haystack = [
        item.capability_key,
        item.display_name.en,
        item.display_name.zh,
        item.summary.en,
        item.summary.zh,
        item.provider,
        item.category,
        ...item.legacy_names,
        ...item.studio_search_terms,
      ]
        .join(' ')
        .toLowerCase()
      if (!haystack.includes(q)) return false
    }
    return true
  })
})

function visibleMatrix(item: CatalogCapabilityItem): CatalogMatrixRow[] {
  if (selectedPlatform.value === 'all') return item.matrix
  return item.matrix.filter((r) => rowMatchesPlatform(r, selectedPlatform.value))
}

function installAllowedForVisible(item: CatalogCapabilityItem): boolean {
  return visibleMatrix(item).some((r) => r.optional_package_available)
}

function deliveryLabel(model: string): string {
  const map: Record<string, [string, string]> = {
    platform_delegated: ['Platform-delegated', '平台代办'],
    builtin: ['Built-in', '系统内置'],
    on_demand_service: ['On-demand service', '按需服务'],
    optional_install: ['Optional install', '可选安装'],
  }
  const pair = map[model]
  return pair ? (zh.value ? pair[1] : pair[0]) : model
}

function statusLabel(status: string): string {
  const map: Record<string, [string, string]> = {
    supported: ['Supported', '已支持'],
    preview: ['Preview only', '预览（非通用支持）'],
    host_only: ['Host only', '仅宿主可用'],
    pending_verification: ['Pending verification', '待核验'],
    unsupported: ['Unsupported', '未提供'],
  }
  const pair = map[status]
  return pair ? (zh.value ? pair[1] : pair[0]) : status
}

function appHref(appId: string | null): string | null {
  if (!appId) return null
  return `${prefix.value}/apps`
}

const currentQueryString = computed(() => {
  const params = new URLSearchParams()
  params.set('v', selectedVersion.value)
  if (selectedPlatform.value !== 'all') params.set('platform', selectedPlatform.value)
  if (selectedCategory.value !== 'all') params.set('cat', selectedCategory.value)
  if (selectedCap.value) params.set('cap', selectedCap.value)
  if (searchQuery.value.trim()) params.set('q', searchQuery.value.trim())
  return params.toString()
})

const otherLocaleHref = computed(() => {
  const base = zh.value ? '/os/capabilities' : '/zh/os/capabilities'
  const qs = currentQueryString.value
  const hash = selectedCap.value && !unknownCapability.value ? `#cap-${selectedCap.value}` : ''
  return `${base}${qs ? '?' + qs : ''}${hash}`
})

function syncUrlFromState() {
  if (typeof window === 'undefined') return
  const qs = currentQueryString.value
  const hash = selectedCap.value && !unknownCapability.value ? `#cap-${selectedCap.value}` : ''
  const next = `${window.location.pathname}${qs ? '?' + qs : ''}${hash}`
  window.history.replaceState(null, '', next)
  window.dispatchEvent(new Event('acs-url-sync'))
}

function readStateFromUrl() {
  if (typeof window === 'undefined') return
  const params = new URLSearchParams(window.location.search)
  const v = params.get('v')
  if (v) {
    if (versionsByKey.value.has(v)) {
      selectedVersion.value = v
      unknownVersion.value = ''
    } else {
      unknownVersion.value = v
    }
  }
  const plat = params.get('platform')
  if (plat) selectedPlatform.value = plat
  const cat = params.get('cat')
  if (cat) selectedCategory.value = cat
  const cap = params.get('cap')
  if (cap) {
    selectedCap.value = cap
  } else if (window.location.hash.startsWith('#cap-')) {
    selectedCap.value = window.location.hash.slice(5)
  }
  const q = params.get('q')
  if (q) searchQuery.value = q
}

function resetFilters() {
  selectedPlatform.value = 'all'
  selectedCategory.value = 'all'
  selectedCap.value = ''
  searchQuery.value = ''
  unknownVersion.value = ''
  syncUrlFromState()
}

function selectCapability(key: string) {
  selectedCap.value = selectedCap.value === key ? '' : key
  syncUrlFromState()
}

onMounted(() => {
  readStateFromUrl()
  if (typeof window !== 'undefined') {
    window.dispatchEvent(new Event('acs-url-sync'))
  }
})

watch([selectedVersion, selectedPlatform, selectedCategory, selectedCap, searchQuery], () => {
  syncUrlFromState()
})
</script>

<template>
  <div class="acs-catalog" :data-active-version="activeBundle.version" :data-content-sha256="activeBundle.content_sha256">
    <header class="acs-header">
      <p class="acs-eyebrow">{{ zh ? 'AutoOS · 系统能力目录（ACS）' : 'AutoOS · System Capability Directory (ACS)' }}</p>
      <h1>{{ zh ? 'AutoOS 系统能力目录' : 'AutoOS System Capabilities' }}</h1>
      <p class="acs-lead">
        {{
          zh
            ? '按发行版本与目标平台核对公开支持的能力、限制、提供方、示例与 ACS Studio 检索词。本页内容完全由冻结的公开版本快照静态生成，不探测访客本机服务。'
            : 'Inspect publicly supported system capabilities, limits, providers, examples, and ACS Studio search terms by release version and platform. Generated statically from pinned public snapshots without probing visitor devices.'
        }}
      </p>
      <nav class="acs-nav-links" :aria-label="zh ? '关联页面' : 'Related pages'">
        <a :href="prefix + '/os'">{{ zh ? '← 返回 AutoOS 总览' : '← Back to AutoOS overview' }}</a>
        <a :href="prefix + '/apps'">{{ zh ? '浏览 Auto 应用 →' : 'Explore Auto apps →' }}</a>
        <a class="acs-locale-preserve" :href="otherLocaleHref">{{ zh ? 'Switch to English (keep filters)' : '切换到中文（保留筛选）' }}</a>
      </nav>
      <div class="acs-meta-strip">
        <span data-testid="active-version-badge"><strong>{{ zh ? '当前版本：' : 'Version: ' }}</strong>{{ activeBundle.version }}</span>
        <span data-testid="snapshot-digest"><strong>SHA-256: </strong><code>{{ activeBundle.content_sha256.slice(0, 16) }}</code></span>
        <span>{{ zh ? '离线静态快照 · 无本机探测' : 'Static release snapshot · No local probing' }}</span>
      </div>
    </header>

    <section class="acs-use-cases" aria-labelledby="acs-use-cases-heading">
      <h2 id="acs-use-cases-heading">{{ zh ? '典型使用场景' : 'Common Use Cases' }}</h2>
      <ul class="acs-use-case-list">
        <li v-for="(uc, idx) in featuredUseCases" :key="`${uc.capability_key}-${idx}`">
          <a :href="`#cap-${uc.capability_key}`" @click.prevent="selectCapability(uc.capability_key)">
            <strong>{{ uc.title }}</strong>: {{ uc.use_case }}
          </a>
        </li>
      </ul>
    </section>

    <section class="acs-controls" :aria-label="zh ? '版本与平台筛选' : 'Version and platform filters'">
      <div class="acs-filter-grid">
        <label>
          <span>{{ zh ? '发行版本' : 'Release version' }}</span>
          <select v-model="selectedVersion" data-testid="filter-version">
            <option v-for="v in ACS_CATALOG.versions" :key="v.version" :value="v.version">
              {{ zh ? v.label_zh : v.label_en }}
            </option>
          </select>
        </label>
        <label>
          <span>{{ zh ? '目标平台' : 'Platform' }}</span>
          <select v-model="selectedPlatform" data-testid="filter-platform">
            <option value="all">{{ zh ? '全部平台' : 'All platforms' }}</option>
            <option v-for="p in platformOptions" :key="p.value" :value="p.value">{{ p.label }}</option>
          </select>
        </label>
        <label>
          <span>{{ zh ? '能力类别' : 'Category' }}</span>
          <select v-model="selectedCategory" data-testid="filter-category">
            <option value="all">{{ zh ? '全部类别' : 'All categories' }}</option>
            <option v-for="cat in categoryOptions" :key="cat" :value="cat">{{ cat }}</option>
          </select>
        </label>
        <label>
          <span>{{ zh ? '搜索动作、旧名或提供方' : 'Search action, legacy key, or provider' }}</span>
          <input
            v-model="searchQuery"
            type="search"
            data-testid="filter-search"
            :placeholder="zh ? '例如：截图、todo、downloads' : 'e.g. screenshot, todo, downloads'"
          />
        </label>
      </div>
      <div class="acs-filter-actions">
        <span data-testid="result-count">
          {{ zh ? `显示 ${filteredItems.length} / ${activeBundle.items.length} 项能力` : `Showing ${filteredItems.length} of ${activeBundle.items.length} capabilities` }}
        </span>
        <button type="button" class="acs-reset-btn" data-testid="reset-filters" @click="resetFilters">
          {{ zh ? '重置筛选与选中项' : 'Reset filters' }}
        </button>
      </div>
    </section>

    <div v-if="unknownVersion" class="acs-notice acs-notice-warn" data-testid="unknown-version-notice" role="status">
      {{
        zh
          ? `未找到版本 “${unknownVersion}” 的公开快照，当前保留展示 ${activeBundle.version}。`
          : `No public snapshot found for version "${unknownVersion}". Showing ${activeBundle.version} instead.`
      }}
    </div>

    <div v-if="unknownCapability" class="acs-notice acs-notice-warn" data-testid="unknown-capability-notice" role="status">
      <p>
        {{
          zh
            ? `在版本 ${activeBundle.version} 中未找到能力键 “${unknownCapability}”。以下显示该版本的完整目录以便检索。`
            : `Capability key "${unknownCapability}" is not present in version ${activeBundle.version}. Showing available capabilities below.`
        }}
      </p>
      <button type="button" class="acs-reset-btn" data-testid="clear-unknown-cap" @click="resetFilters">
        {{ zh ? '返回全部能力' : 'Return to full directory' }}
      </button>
    </div>

    <div v-if="filteredItems.length === 0" class="acs-notice" data-testid="empty-filter-notice" role="status">
      <p>{{ zh ? '当前筛选条件下无匹配的系统能力。' : 'No system capabilities match the current filter combination.' }}</p>
      <button type="button" class="acs-reset-btn" data-testid="empty-reset-btn" @click="resetFilters">
        {{ zh ? '清除筛选条件' : 'Clear filters' }}
      </button>
    </div>

    <section class="acs-items" aria-labelledby="acs-directory-heading">
      <h2 id="acs-directory-heading">{{ zh ? '全量支持矩阵与限制' : 'Full Support Matrix & Limits' }}</h2>
      <article
        v-for="item in filteredItems"
        :id="item.anchor"
        :key="item.capability_key"
        class="acs-card"
        :class="{ 'is-selected': selectedCap === item.capability_key }"
        :data-capability-key="item.capability_key"
        :data-provider="item.provider"
        :data-delivery-model="item.delivery_model"
        :data-install-allowed="String(installAllowedForVisible(item))"
      >
        <div class="acs-card-head">
          <div>
            <h3>
              <a :href="`#${item.anchor}`" @click.prevent="selectCapability(item.capability_key)">
                {{ zh ? item.display_name.zh : item.display_name.en }}
              </a>
              <code class="acs-key">{{ item.capability_key }}</code>
            </h3>
            <p class="acs-summary">{{ zh ? item.summary.zh : item.summary.en }}</p>
          </div>
          <div class="acs-badges">
            <span class="acs-badge">{{ deliveryLabel(item.delivery_model) }}</span>
            <span class="acs-badge acs-badge-muted">{{ item.category }}</span>
            <span class="acs-badge acs-badge-muted">{{ zh ? '提供方：' : 'Provider: ' }}{{ item.provider }}</span>
          </div>
        </div>

        <div class="acs-table-wrap">
          <table class="acs-matrix">
            <thead>
              <tr>
                <th>{{ zh ? '平台 / 宿主' : 'Platform / Host' }}</th>
                <th>{{ zh ? '操作与契约' : 'Operation & Contract' }}</th>
                <th>{{ zh ? '接入方式' : 'Access' }}</th>
                <th>{{ zh ? '支持状态' : 'Support Status' }}</th>
                <th>{{ zh ? '限制与说明' : 'Limitations & Notes' }}</th>
              </tr>
            </thead>
            <tbody>
              <tr
                v-for="(row, ridx) in visibleMatrix(item)"
                :key="`${item.capability_key}-${row.target_os}-${row.target_arch}-${row.host}-${row.operation}-${row.access_mode}-${ridx}`"
                :data-support-status="row.support_status"
                :data-target="`${row.target_os}/${row.target_arch}`"
                :data-access-mode="row.access_mode"
              >
                <td>{{ row.target_os }}/{{ row.target_arch }} · {{ row.host }}</td>
                <td><code>{{ row.operation }}</code><br /><small>{{ row.contract_version }}</small></td>
                <td><code>{{ row.access_mode }}</code></td>
                <td>
                  <span class="acs-status" :class="`status-${row.support_status}`" :data-status="row.support_status">
                    {{ statusLabel(row.support_status) }}
                  </span>
                </td>
                <td>
                  <div v-if="row.unsupported_reason" class="acs-reason">{{ row.unsupported_reason }}</div>
                  <ul v-if="row.limitations.length" class="acs-inline-list">
                    <li v-for="lim in row.limitations" :key="lim">{{ lim }}</li>
                  </ul>
                </td>
              </tr>
            </tbody>
          </table>
        </div>

        <div class="acs-card-meta">
          <div>
            <strong>{{ zh ? 'ACS Studio 检索词：' : 'Studio search terms: ' }}</strong>
            <span>{{ item.studio_search_terms.join(', ') }}</span>
          </div>
          <div v-if="item.legacy_names.length">
            <strong>{{ zh ? '兼容旧名：' : 'Legacy aliases: ' }}</strong>
            <code>{{ item.legacy_names.join(', ') }}</code>
          </div>
          <div v-if="item.examples.length">
            <strong>{{ zh ? '参考示例：' : 'Examples: ' }}</strong>
            <span v-for="ex in item.examples" :key="ex.id" class="acs-example-chip">
              {{ zh ? ex.title.zh : ex.title.en }} (<code>{{ ex.ref }}</code>)
            </span>
          </div>
        </div>

        <div class="acs-card-footer">
          <a v-if="appHref(item.app_id)" :href="appHref(item.app_id)!">
            {{ zh ? `查看关联应用 (${item.app_id}) →` : `Related app (${item.app_id}) →` }}
          </a>
          <span v-else class="acs-no-app">
            {{ zh ? '无独立桌面应用（由系统/平台或无界面提供方承接）' : 'No standalone desktop app (provided by host/platform or headless crate)' }}
          </span>
          <a
            v-if="installAllowedForVisible(item)"
            class="acs-install-btn"
            data-testid="install-artifact-btn"
            href="https://pacs.auto-lang.cn/"
            rel="noopener noreferrer"
          >
            {{ zh ? '前往 AutoPacs 获取正式制品' : 'Get official artifact on AutoPacs' }}
          </a>
        </div>
      </article>
    </section>
  </div>
</template>

<style scoped>
.acs-catalog { max-width: 1080px; margin: 0 auto; padding: 1.5rem 0 3rem; color: var(--vp-c-text-1); }
.acs-eyebrow { font-size: .85rem; font-weight: 600; color: var(--vp-c-brand-1); margin: 0 0 .5rem; }
.acs-header h1 { font-size: clamp(1.75rem, 4vw, 2.5rem); line-height: 1.25; margin: 0 0 1rem; }
.acs-lead { color: var(--vp-c-text-2); line-height: 1.8; margin: 0 0 1rem; }
.acs-nav-links { display: flex; flex-wrap: wrap; gap: .5rem 1.25rem; margin-bottom: 1rem; }
.acs-nav-links a { display: inline-flex; align-items: center; min-height: 44px; font-weight: 600; color: var(--vp-c-brand-1); }
.acs-meta-strip { display: flex; flex-wrap: wrap; gap: .75rem 1.5rem; padding: .75rem 1rem; border-radius: 8px; background: var(--vp-c-bg-soft); border: 1px solid var(--vp-c-divider); font-size: .9rem; }
.acs-use-cases { margin: 1.75rem 0; }
.acs-use-case-list { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: .6rem; padding: 0; list-style: none; }
.acs-use-case-list li { padding: .6rem .85rem; border: 1px solid var(--vp-c-divider); border-radius: 8px; background: var(--vp-c-bg-soft); }
.acs-use-case-list a { color: var(--vp-c-text-1); text-decoration: none; display: block; }
.acs-use-case-list a:hover { color: var(--vp-c-brand-1); }
.acs-controls { margin: 1.5rem 0; padding: 1rem; border: 1px solid var(--vp-c-divider); border-radius: 10px; background: var(--vp-c-bg-soft); }
.acs-filter-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: .85rem; }
.acs-filter-grid label { display: flex; flex-direction: column; gap: .35rem; font-size: .88rem; font-weight: 600; }
.acs-filter-grid select, .acs-filter-grid input { padding: .5rem .65rem; border: 1px solid var(--vp-c-divider); border-radius: 6px; background: var(--vp-c-bg); color: var(--vp-c-text-1); font-size: .92rem; min-height: 40px; }
.acs-filter-actions { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: .75rem; margin-top: .85rem; font-size: .9rem; color: var(--vp-c-text-2); }
.acs-reset-btn { padding: .4rem .85rem; border: 1px solid var(--vp-c-divider); border-radius: 6px; background: var(--vp-c-bg); color: var(--vp-c-text-1); cursor: pointer; font-weight: 600; min-height: 36px; }
.acs-reset-btn:hover { border-color: var(--vp-c-brand-1); color: var(--vp-c-brand-1); }
.acs-notice { margin: 1rem 0; padding: 1rem; border-radius: 8px; border: 1px solid var(--vp-c-divider); background: var(--vp-c-bg-soft); }
.acs-notice-warn { border-color: var(--vp-c-warning-1, #d97706); }
.acs-card { margin: 1.25rem 0; padding: 1.25rem; border: 1px solid var(--vp-c-divider); border-radius: 10px; background: var(--vp-c-bg-soft); scroll-margin-top: 84px; }
.acs-card.is-selected { border-color: var(--vp-c-brand-1); box-shadow: 0 0 0 1px var(--vp-c-brand-1); }
.acs-card-head { display: flex; flex-wrap: wrap; justify-content: space-between; gap: .75rem; margin-bottom: .9rem; }
.acs-card-head h3 { margin: 0 0 .35rem; display: flex; flex-wrap: wrap; align-items: center; gap: .5rem; }
.acs-key { font-size: .8rem; padding: .15rem .4rem; border-radius: 4px; background: var(--vp-c-bg); border: 1px solid var(--vp-c-divider); }
.acs-summary { margin: 0; color: var(--vp-c-text-2); }
.acs-badges { display: flex; flex-wrap: wrap; gap: .4rem; align-items: flex-start; }
.acs-badge { font-size: .78rem; font-weight: 600; padding: .2rem .55rem; border-radius: 999px; background: var(--vp-c-brand-soft); color: var(--vp-c-brand-1); }
.acs-badge-muted { background: var(--vp-c-bg); color: var(--vp-c-text-2); border: 1px solid var(--vp-c-divider); }
.acs-table-wrap { overflow-x: auto; max-width: 100%; }
.acs-matrix { width: 100%; border-collapse: collapse; font-size: .88rem; }
.acs-matrix th, .acs-matrix td { padding: .5rem .65rem; border-top: 1px solid var(--vp-c-divider); text-align: left; vertical-align: top; }
.acs-status { display: inline-block; padding: .15rem .5rem; border-radius: 999px; font-size: .78rem; font-weight: 600; white-space: nowrap; }
.status-supported { background: #dcfce7; color: #166534; }
.status-preview { background: #fef3c7; color: #92400e; }
.status-host_only { background: #e0e7ff; color: #3730a3; }
.status-pending_verification { background: #f3f4f6; color: #374151; }
.status-unsupported { background: #fee2e2; color: #991b1b; }
.acs-reason { color: #b91c1c; font-weight: 600; margin-bottom: .25rem; }
.acs-inline-list { margin: 0; padding-left: 1.1rem; }
.acs-card-meta { margin-top: .85rem; display: flex; flex-direction: column; gap: .35rem; font-size: .86rem; color: var(--vp-c-text-2); }
.acs-example-chip { margin-right: .6rem; }
.acs-card-footer { margin-top: .9rem; padding-top: .75rem; border-top: 1px solid var(--vp-c-divider); display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: .75rem; }
.acs-no-app { font-size: .86rem; color: var(--vp-c-text-2); }
.acs-install-btn { padding: .45rem .9rem; border-radius: 6px; background: var(--vp-c-brand-1); color: #fff; font-weight: 600; text-decoration: none; }
</style>
