/**
 * PLAN-1465 (ACS-16C) — V-03 input validation & parity tests.
 * Run: node --test tests/acs-catalog-input.test.mjs
 */

import test from 'node:test'
import assert from 'node:assert/strict'
import crypto from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import {
  AcsCatalogInputError,
  canonicalJsonBytes,
  loadPinnedCatalogBundle,
  prepareAcsCatalog,
} from '../scripts/acs-catalog.mjs'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const WEBSITE_ROOT = path.resolve(__dirname, '..')
const PINNED_DIR = path.join(WEBSITE_ROOT, 'content', 'acs-catalog')

function makeTempCopy() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'acs-web-test-'))
  fs.cpSync(PINNED_DIR, dir, { recursive: true })
  return dir
}

function sha256(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex')
}

test('V-03.1: missing snapshot blocks publish and preserves previous generated output', () => {
  const tmp = makeTempCopy()
  const outFile = path.join(tmp, 'out', 'acs-catalog.generated.ts')
  try {
    prepareAcsCatalog({ inputDir: tmp, outputFile: outFile })
    const priorBytes = fs.readFileSync(outFile, 'utf8')

    fs.rmSync(path.join(tmp, 'v0.6.0-rc1', 'acs-catalog.public.json'))
    assert.throws(
      () => prepareAcsCatalog({ inputDir: tmp, outputFile: outFile }),
      (err) => err instanceof AcsCatalogInputError && /missing catalog file/.test(err.message),
    )
    assert.equal(fs.readFileSync(outFile, 'utf8'), priorBytes)
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
})

test('V-03.2: substituting another version snapshot is rejected even if sha256 is recomputed', () => {
  const tmp = makeTempCopy()
  const outFile = path.join(tmp, 'out', 'acs-catalog.generated.ts')
  try {
    prepareAcsCatalog({ inputDir: tmp, outputFile: outFile })
    const priorBytes = fs.readFileSync(outFile, 'utf8')

    // Copy v0.5.0 bytes into v0.6.0-rc1 slot and update manifest sha256 to match bytes
    const v05Bytes = fs.readFileSync(path.join(tmp, 'v0.5.0', 'acs-catalog.public.json'))
    fs.writeFileSync(path.join(tmp, 'v0.6.0-rc1', 'acs-catalog.public.json'), v05Bytes)
    const manifestPath = path.join(tmp, 'manifest.json')
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'))
    manifest.versions[0].sha256 = sha256(v05Bytes)
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n')

    assert.throws(
      () => prepareAcsCatalog({ inputDir: tmp, outputFile: outFile }),
      (err) => err instanceof AcsCatalogInputError && /version mismatch/.test(err.message),
    )
    assert.equal(fs.readFileSync(outFile, 'utf8'), priorBytes)
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
})

test('V-03.3: corrupted file sha256 or tampered content_sha256 is rejected', () => {
  const tmp = makeTempCopy()
  const outFile = path.join(tmp, 'out', 'acs-catalog.generated.ts')
  try {
    prepareAcsCatalog({ inputDir: tmp, outputFile: outFile })
    const priorBytes = fs.readFileSync(outFile, 'utf8')

    // Case A: file sha256 mismatch
    const snapPath = path.join(tmp, 'v0.6.0-rc1', 'acs-catalog.public.json')
    const orig = fs.readFileSync(snapPath, 'utf8')
    fs.writeFileSync(snapPath, orig + ' ')
    assert.throws(
      () => prepareAcsCatalog({ inputDir: tmp, outputFile: outFile }),
      (err) => err instanceof AcsCatalogInputError && /file sha256 mismatch/.test(err.message),
    )
    assert.equal(fs.readFileSync(outFile, 'utf8'), priorBytes)

    // Case B: tampered content_sha256 with updated manifest file sha256
    const doc = JSON.parse(orig)
    doc.integrity.content_sha256 = '0'.repeat(64)
    const tamperedBytes = canonicalJsonBytes(doc)
    fs.writeFileSync(snapPath, tamperedBytes)
    const manifestPath = path.join(tmp, 'manifest.json')
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'))
    manifest.versions[0].sha256 = sha256(tamperedBytes)
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n')

    assert.throws(
      () => prepareAcsCatalog({ inputDir: tmp, outputFile: outFile }),
      (err) => err instanceof AcsCatalogInputError && /content_sha256 mismatch/.test(err.message),
    )
    assert.equal(fs.readFileSync(outFile, 'utf8'), priorBytes)
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
})

test('V-03.4: private fields and machine-local paths are rejected', () => {
  const tmp = makeTempCopy()
  const outFile = path.join(tmp, 'out', 'acs-catalog.generated.ts')
  try {
    const snapPath = path.join(tmp, 'v0.5.0', 'acs-catalog.public.json')
    const manifestPath = path.join(tmp, 'manifest.json')
    const baseDoc = JSON.parse(fs.readFileSync(snapPath, 'utf8'))

    // Private field injection with recomputed digests
    const withSecret = structuredClone(baseDoc)
    withSecret.capabilities[0].token = 'leak-secret'
    const body1 = Object.fromEntries(Object.entries(withSecret).filter(([k]) => k !== 'integrity'))
    withSecret.integrity.content_sha256 = sha256(canonicalJsonBytes(body1))
    const bytes1 = canonicalJsonBytes(withSecret)
    fs.writeFileSync(snapPath, bytes1)
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'))
    manifest.versions[1].sha256 = sha256(bytes1)
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n')

    assert.throws(
      () => prepareAcsCatalog({ inputDir: tmp, outputFile: outFile }),
      (err) => err instanceof AcsCatalogInputError && /private field forbidden/.test(err.message),
    )

    // Machine-local path injection (= delimiter included)
    const withPath = structuredClone(baseDoc)
    withPath.records[0].limitations.push('path=/home/zpm/autostack/auto-os')
    const body2 = Object.fromEntries(Object.entries(withPath).filter(([k]) => k !== 'integrity'))
    withPath.integrity.content_sha256 = sha256(canonicalJsonBytes(body2))
    const bytes2 = canonicalJsonBytes(withPath)
    fs.writeFileSync(snapPath, bytes2)
    manifest.versions[1].sha256 = sha256(bytes2)
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n')

    assert.throws(
      () => prepareAcsCatalog({ inputDir: tmp, outputFile: outFile }),
      (err) => err instanceof AcsCatalogInputError && /private or local path forbidden/.test(err.message),
    )
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
})

test('V-03.5: valid historical version (v0.5.0) rebuilds cleanly and matches snapshot item-by-item', () => {
  const tmp = makeTempCopy()
  const outFile = path.join(tmp, 'out', 'acs-catalog.generated.ts')
  try {
    const manifestPath = path.join(tmp, 'manifest.json')
    const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'))
    manifest.default_version = '0.5.0'
    manifest.versions = manifest.versions.filter((v) => v.version === '0.5.0')
    fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n')

    const bundle = prepareAcsCatalog({ inputDir: tmp, outputFile: outFile })
    assert.equal(bundle.default_version, '0.5.0')
    assert.equal(bundle.versions.length, 1)
    assert.equal(bundle.versions[0].version, '0.5.0')
    assert.ok(fs.existsSync(outFile))

    // Item-by-item parity against raw pinned snapshots (full pinned dir)
    const full = loadPinnedCatalogBundle(PINNED_DIR)
    assert.deepEqual(full.versions.map((v) => v.version), ['0.6.0-rc1', '0.5.0'])
    for (const ver of full.versions) {
      const rawSnap = JSON.parse(
        fs.readFileSync(path.join(PINNED_DIR, `v${ver.version}`, 'acs-catalog.public.json'), 'utf8'),
      )
      assert.equal(ver.content_sha256, rawSnap.integrity.content_sha256)
      assert.deepEqual(
        ver.items.map((i) => i.capability_key),
        rawSnap.capabilities.map((c) => c.capability_key).sort(),
      )
      for (const item of ver.items) {
        const expectedRows = rawSnap.records.filter((r) => r.capability_key === item.capability_key)
        assert.equal(item.matrix.length, expectedRows.length)
        for (let i = 0; i < expectedRows.length; i++) {
          assert.equal(item.matrix[i].operation, expectedRows[i].operation)
          assert.equal(item.matrix[i].provider, expectedRows[i].provider)
          assert.equal(item.matrix[i].support_status, expectedRows[i].support_status)
          assert.deepEqual(item.matrix[i].limitations, expectedRows[i].limitations)
        }
      }
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
})
