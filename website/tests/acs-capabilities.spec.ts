/**
 * PLAN-1465 (ACS-16C) — V-02 E2E & V-01 bilingual static output parity tests.
 */

import { test, expect } from '@playwright/test'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const PINNED_DIR = path.resolve(__dirname, '..', 'content', 'acs-catalog')
const SNAP_06 = JSON.parse(
  fs.readFileSync(path.join(PINNED_DIR, 'v0.6.0-rc1', 'acs-catalog.public.json'), 'utf8'),
)
const SNAP_05 = JSON.parse(
  fs.readFileSync(path.join(PINNED_DIR, 'v0.5.0', 'acs-catalog.public.json'), 'utf8'),
)

function attachNoLocalProbeGuard(page: import('@playwright/test').Page) {
  const forbiddenRequests: string[] = []
  const errors: string[] = []
  page.on('request', (req) => {
    const url = new URL(req.url())
    if (url.pathname.startsWith('/api/')) {
      forbiddenRequests.push(req.url())
    }
    const allowedPort = String(process.env.AUTO_WEBSITE_TEST_PORT || 4173)
    if (
      (url.hostname === 'localhost' || url.hostname === '127.0.0.1') &&
      url.port !== allowedPort
    ) {
      forbiddenRequests.push(req.url())
    }
  })
  page.on('pageerror', (err) => errors.push(err.message))
  page.on('console', (msg) => {
    if (msg.type() === 'error' || msg.text().includes('[Vue warn]')) errors.push(msg.text())
  })
  return { forbiddenRequests, errors }
}

for (const zh of [false, true]) {
  const prefix = zh ? '/zh' : ''
  const route = `${prefix}/os/capabilities`

  test(`V-01/V-02 item-by-item parity, SSR readability, and zero local probes: ${route}`, async ({ page, request }) => {
    const { forbiddenRequests, errors } = attachNoLocalProbeGuard(page)

    // Static SSR HTML survives without client JS or Launcher
    const res = await request.get(route)
    expect(res.ok()).toBe(true)
    const html = await res.text()
    expect(html).not.toContain('class="VPNotFound"')
    for (const cap of SNAP_06.capabilities) {
      expect(html, `missing static anchor cap-${cap.capability_key}`).toContain(`id="cap-${cap.capability_key}"`)
      expect(html).toContain(zh ? cap.display_name.zh : cap.display_name.en)
    }

    await page.goto(route)
    await expect(page.locator('.acs-catalog')).toHaveAttribute('data-active-version', '0.6.0-rc1')
    await expect(page.locator('.acs-catalog')).toHaveAttribute('data-content-sha256', SNAP_06.integrity.content_sha256)

    // Compare every capability key, provider, install button rule, and matrix row status/limitations
    const cards = page.locator('.acs-card')
    const renderedKeys = await cards.evaluateAll((nodes) => nodes.map((n) => n.getAttribute('data-capability-key')))
    expect(renderedKeys).toEqual(SNAP_06.capabilities.map((c: any) => c.capability_key).sort())

    for (const cap of SNAP_06.capabilities) {
      const card = page.locator(`#cap-${cap.capability_key}`)
      await expect(card).toHaveAttribute('data-provider', cap.provider)
      const expectedRows = SNAP_06.records.filter((r: any) => r.capability_key === cap.capability_key)
      const hasFormalArtifact = expectedRows.some(
        (r: any) => r.optional_package && r.optional_package.available === true && r.optional_package.artifact_ref,
      )
      await expect(card).toHaveAttribute('data-install-allowed', String(hasFormalArtifact))
      await expect(card.getByTestId('install-artifact-btn')).toHaveCount(hasFormalArtifact ? 1 : 0)

      // Verify preview / host_only never labeled as general supported
      const rows = card.locator('tbody tr')
      await expect(rows).toHaveCount(expectedRows.length)
      for (let i = 0; i < expectedRows.length; i++) {
        const expRow = expectedRows[i]
        const domRow = rows.nth(i)
        await expect(domRow).toHaveAttribute('data-support-status', expRow.support_status)
        if (expRow.support_status === 'host_only' || expRow.support_status === 'preview') {
          const badgeText = await domRow.locator('.acs-status').innerText()
          expect(badgeText).not.toMatch(/^(Supported|已支持)$/)
        }
        for (const lim of expRow.limitations) {
          await expect(domRow).toContainText(lim)
        }
      }
    }

    expect(forbiddenRequests).toEqual([])
    expect(errors).toEqual([])
  })

  test(`V-02 navigation round-trip, historical version lock, locale switch, empty/unknown recovery, viewports: ${route}`, async ({ page }) => {
    const { forbiddenRequests, errors } = attachNoLocalProbeGuard(page)

    // 1. OS -> Capabilities -> Apps -> Capabilities round-trip
    await page.goto(`${prefix}/os`)
    await page.locator(`.intro-links a[href="${route}"]`).click()
    await expect(page).toHaveURL(new RegExp(`${route}$`))
    await page.locator(`.acs-nav-links a[href="${prefix}/apps"]`).click()
    await expect(page).toHaveURL(new RegExp(`${prefix}/apps$`))
    await page.locator(`.resource-links a[href="${route}"]`).click()
    await expect(page).toHaveURL(new RegExp(`${route}$`))

    // 2. Historical version direct link stays on 0.5.0 (never auto-replaced by 0.6.0-rc1)
    await page.goto(`${route}?v=0.5.0&platform=windows/amd64&cat=capture&cap=screenshot`)
    await expect(page.locator('.acs-catalog')).toHaveAttribute('data-active-version', '0.5.0')
    await expect(page.locator('.acs-catalog')).toHaveAttribute('data-content-sha256', SNAP_05.integrity.content_sha256)
    await expect(page.locator('#cap-screenshot tbody tr').first()).toHaveAttribute('data-support-status', 'unsupported')
    await expect(page.locator('#cap-screenshot')).toContainText('Windows region capture adapter scheduled for v0.6')

    // 3. Language switch (BOTH in-page link AND top navbar .nav-lang) retains version, platform, category, and selected capability
    const otherRoute = zh ? '/os/capabilities' : '/zh/os/capabilities'
    const navLang = page.locator('header.site-navbar a.nav-lang').first()
    await expect(navLang).toHaveAttribute('href', /v=0\.5\.0/)
    await navLang.click()
    await expect(page).toHaveURL(new RegExp(`${otherRoute}\\?`))
    const navSwitchedUrl = new URL(page.url())
    expect(navSwitchedUrl.searchParams.get('v')).toBe('0.5.0')
    expect(navSwitchedUrl.searchParams.get('platform')).toBe('windows/amd64')
    expect(navSwitchedUrl.searchParams.get('cat')).toBe('capture')
    expect(navSwitchedUrl.searchParams.get('cap')).toBe('screenshot')
    await expect(page.locator('.acs-catalog')).toHaveAttribute('data-active-version', '0.5.0')

    // Switch back via in-page locale link and verify interactive filter update also propagates to .nav-lang
    await page.locator('.acs-locale-preserve').click()
    await expect(page).toHaveURL(new RegExp(`${route}\\?`))
    await page.getByTestId('reset-filters').click()
    await page.getByTestId('filter-version').selectOption('0.6.0-rc1')
    await page.getByTestId('filter-platform').selectOption('linux/amd64')
    await page.getByTestId('filter-category').selectOption('all')
    await expect(page.locator('#cap-downloads')).toBeVisible()
    await expect(page.locator('#cap-downloads').getByTestId('install-artifact-btn')).toHaveCount(0)
    await expect(page.locator('header.site-navbar a.nav-lang').first()).toHaveAttribute('href', /platform=linux(%2F|\/)amd64/)

    // 4. Unknown capability key & recovery
    await page.goto(`${route}?v=0.6.0-rc1&cap=nonexistent-cap`)
    await expect(page.getByTestId('unknown-capability-notice')).toBeVisible()
    await page.getByTestId('clear-unknown-cap').click()
    await expect(page.getByTestId('unknown-capability-notice')).toHaveCount(0)
    await expect(page.locator('.acs-card')).toHaveCount(SNAP_06.capabilities.length)

    // 5. Empty filter & reset
    await page.getByTestId('filter-search').fill('zzz-no-match-capability-999')
    await expect(page.getByTestId('empty-filter-notice')).toBeVisible()
    await page.getByTestId('empty-reset-btn').click()
    await expect(page.locator('.acs-card')).toHaveCount(SNAP_06.capabilities.length)

    // 6. Mobile (390) & wide (1440) zero horizontal page overflow
    for (const width of [390, 1440]) {
      await page.setViewportSize({ width, height: 900 })
      const dims = await page.evaluate(() => ({
        w: window.innerWidth,
        scroll: document.documentElement.scrollWidth,
      }))
      expect(dims.scroll, `${route}@${width}`).toBeLessThanOrEqual(dims.w + 1)
    }

    expect(forbiddenRequests).toEqual([])
    expect(errors).toEqual([])
  })
}
