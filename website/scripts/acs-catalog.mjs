/**
 * PLAN-1465 (ACS-16C) — Pinned ACS public catalog loader, verifier, and static generator.
 *
 * Reads ONLY from the pinned website snapshot directory (website/content/acs-catalog/
 * by default, or explicit AUTO_ACS_CATALOG_DIR for isolated tests). Never implicitly
 * reads sibling developer checkouts.
 */

import crypto from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'

export const MANIFEST_SCHEMA = 'acs.website-catalog-manifest/1'
export const PUBLIC_SCHEMA = 'acs.catalog.public/1'

const HEX64 = /^[0-9a-f]{64}$/
const IDENTITY_FIELDS = [
  'version',
  'target_os',
  'target_arch',
  'host',
  'capability_key',
  'operation',
  'contract_version',
  'provider',
  'access_mode',
]

const VALID_DATA_CLASSES = new Set(['release', 'fixture'])

const VALID_SUPPORT_STATUSES = new Set([
  'supported',
  'pending_verification',
  'unsupported',
  'preview',
  'host_only',
])

const PUBLIC_RECORD_ALLOWLIST = new Set([
  'version',
  'target_os',
  'target_arch',
  'host',
  'capability_key',
  'operation',
  'contract_version',
  'provider',
  'access_mode',
  'delivery_model',
  'interface_tier',
  'support_status',
  'unsupported_reason',
  'display_name',
  'summary',
  'legacy_names',
  'category',
  'entry',
  'optional_package',
  'limitations',
  'examples',
  'params_ref',
  'events_ref',
  'studio_search_terms',
  'artifact_ref',
  'evidence_digest',
])

const PRIVATE_KEY_NAMES = new Set([
  'token',
  'secret',
  'credential',
  'credentials',
  'cred',
  'password',
  'passwd',
  'api_key',
  'auth_header',
  'host_path',
  'local_path',
  'machine_id',
  'user_data',
  'user_email',
  'email',
  'internal_notes',
  'pid',
  'socket_path',
  'build_machine',
  'developer_path',
  'private_key',
])

const PRIVATE_PATH_PATTERNS = [
  /(^|[\s'"(=:,\[])\/(home|Users|root|tmp|var|etc|mnt|Volumes)\//,
  /(^|[\s'"(=:,\[])[A-Za-z]:[/\\]/,
  /file:\/\//,
  /\\\\[A-Za-z0-9_.-]+\\/,
]

export class AcsCatalogInputError extends Error {
  constructor(message) {
    super(message)
    this.name = 'AcsCatalogInputError'
  }
}

function requireCond(cond, msg) {
  if (!cond) throw new AcsCatalogInputError(msg)
}

function sha256Hex(buf) {
  return crypto.createHash('sha256').update(buf).digest('hex')
}

/**
 * Deterministic canonical JSON matching Python's
 * `json.dumps(obj, ensure_ascii=False, indent=2, sort_keys=True) + "\n"`.
 */
export function canonicalJsonBytes(value) {
  function sortDeep(v) {
    if (Array.isArray(v)) return v.map(sortDeep)
    if (v !== null && typeof v === 'object') {
      const out = {}
      for (const k of Object.keys(v).sort()) {
        out[k] = sortDeep(v[k])
      }
      return out
    }
    return v
  }
  return Buffer.from(JSON.stringify(sortDeep(value), null, 2) + '\n', 'utf8')
}

/**
 * Detect duplicate keys at any object nesting level in raw JSON text before JSON.parse.
 */
function assertNoDuplicateKeys(text, label) {
  let i = 0
  const n = text.length

  function skipWs() {
    while (i < n && (text[i] === ' ' || text[i] === '\t' || text[i] === '\r' || text[i] === '\n')) i++
  }

  function readString() {
    if (text[i] !== '"') throw new AcsCatalogInputError(`${label}: expected string at offset ${i}`)
    const start = i
    i++
    while (i < n) {
      const ch = text[i]
      if (ch === '\\') {
        i += 2
        continue
      }
      if (ch === '"') {
        i++
        return JSON.parse(text.slice(start, i))
      }
      i++
    }
    throw new AcsCatalogInputError(`${label}: unterminated string at offset ${start}`)
  }

  function parseValue() {
    skipWs()
    if (i >= n) throw new AcsCatalogInputError(`${label}: unexpected end of JSON`)
    const ch = text[i]
    if (ch === '{') {
      i++
      skipWs()
      const keys = new Set()
      if (text[i] === '}') {
        i++
        return
      }
      while (true) {
        skipWs()
        const k = readString()
        if (keys.has(k)) throw new AcsCatalogInputError(`${label}: duplicate JSON key "${k}"`)
        keys.add(k)
        skipWs()
        if (text[i] !== ':') throw new AcsCatalogInputError(`${label}: expected ':' at offset ${i}`)
        i++
        parseValue()
        skipWs()
        if (text[i] === ',') {
          i++
          continue
        }
        if (text[i] === '}') {
          i++
          return
        }
        throw new AcsCatalogInputError(`${label}: expected ',' or '}' at offset ${i}`)
      }
    } else if (ch === '[') {
      i++
      skipWs()
      if (text[i] === ']') {
        i++
        return
      }
      while (true) {
        parseValue()
        skipWs()
        if (text[i] === ',') {
          i++
          continue
        }
        if (text[i] === ']') {
          i++
          return
        }
        throw new AcsCatalogInputError(`${label}: expected ',' or ']' at offset ${i}`)
      }
    } else if (ch === '"') {
      readString()
    } else {
      // primitive (number, true, false, null)
      const start = i
      while (i < n && !' \t\r\n,}]'.includes(text[i])) i++
      if (i === start) throw new AcsCatalogInputError(`${label}: unexpected token at offset ${i}`)
    }
  }

  parseValue()
}

function readStrictJsonFile(filePath) {
  let st
  try {
    st = fs.lstatSync(filePath)
  } catch {
    throw new AcsCatalogInputError(`missing catalog file: ${filePath}`)
  }
  requireCond(!st.isSymbolicLink() && st.isFile(), `symlink or non-regular file rejected: ${filePath}`)
  const raw = fs.readFileSync(filePath)
  let text
  try {
    text = new TextDecoder('utf-8', { fatal: true }).decode(raw)
  } catch (err) {
    throw new AcsCatalogInputError(`non-UTF-8 file ${filePath}: ${err.message}`)
  }
  assertNoDuplicateKeys(text, filePath)
  let parsed
  try {
    parsed = JSON.parse(text)
  } catch (err) {
    throw new AcsCatalogInputError(`invalid JSON in ${filePath}: ${err.message}`)
  }
  return { raw, parsed }
}

function scanNoPrivateData(obj, p = '$') {
  if (Array.isArray(obj)) {
    obj.forEach((item, idx) => scanNoPrivateData(item, `${p}[${idx}]`))
    return
  }
  if (obj !== null && typeof obj === 'object') {
    for (const [k, v] of Object.entries(obj)) {
      if (PRIVATE_KEY_NAMES.has(k.toLowerCase())) {
        throw new AcsCatalogInputError(`private field forbidden in public snapshot at ${p}.${k}`)
      }
      scanNoPrivateData(v, `${p}.${k}`)
    }
    return
  }
  if (typeof obj === 'string') {
    for (const pat of PRIVATE_PATH_PATTERNS) {
      if (pat.test(obj)) {
        throw new AcsCatalogInputError(`private or local path forbidden in public snapshot at ${p}: ${JSON.stringify(obj)}`)
      }
    }
  }
}

function requireBilingual(obj, ctx) {
  requireCond(obj && typeof obj === 'object' && !Array.isArray(obj), `${ctx}: expected {en, zh}`)
  const keys = Object.keys(obj).sort()
  requireCond(keys.length === 2 && keys[0] === 'en' && keys[1] === 'zh', `${ctx}: exact keys en, zh required`)
  requireCond(typeof obj.en === 'string' && obj.en.trim().length > 0, `${ctx}.en must be non-empty`)
  requireCond(typeof obj.zh === 'string' && obj.zh.trim().length > 0, `${ctx}.zh must be non-empty`)
}

export function verifyPublicSnapshot(doc, { expectedVersion, expectedFileSha256, rawBytes }) {
  requireCond(doc && typeof doc === 'object' && !Array.isArray(doc), 'snapshot must be JSON object')
  requireCond(doc.schema === PUBLIC_SCHEMA, `unsupported snapshot schema: ${doc.schema}`)
  requireCond(
    typeof doc.data_class === 'string' && VALID_DATA_CLASSES.has(doc.data_class),
    `invalid or non-public data_class: ${doc.data_class}`,
  )
  scanNoPrivateData(doc, 'snapshot')

  requireCond(
    typeof expectedFileSha256 === 'string' && HEX64.test(expectedFileSha256),
    `missing or invalid pinned sha256 for ${expectedVersion}: ${expectedFileSha256}`,
  )
  const actualFileSha = sha256Hex(rawBytes ?? canonicalJsonBytes(doc))
  requireCond(
    actualFileSha === expectedFileSha256,
    `snapshot file sha256 mismatch for ${expectedVersion}: expected ${expectedFileSha256}, got ${actualFileSha}`,
  )

  const integrity = doc.integrity
  requireCond(integrity && integrity.algorithm === 'sha256', 'snapshot integrity.algorithm must be sha256')
  requireCond(typeof integrity.content_sha256 === 'string' && HEX64.test(integrity.content_sha256), 'invalid content_sha256')
  const body = {}
  for (const [k, v] of Object.entries(doc)) {
    if (k !== 'integrity') body[k] = v
  }
  const recomputed = sha256Hex(canonicalJsonBytes(body))
  requireCond(
    recomputed === integrity.content_sha256,
    `snapshot content_sha256 mismatch: recorded ${integrity.content_sha256}, recomputed ${recomputed}`,
  )

  const actualVersion = doc.release?.version
  requireCond(typeof actualVersion === 'string' && actualVersion.length > 0, 'missing release.version')
  if (expectedVersion) {
    requireCond(
      actualVersion === expectedVersion,
      `snapshot version mismatch: expected ${expectedVersion}, got ${actualVersion}`,
    )
  }

  requireCond(Array.isArray(doc.capabilities) && doc.capabilities.length > 0, 'snapshot capabilities must be non-empty')
  const capKeys = new Set()
  for (const [idx, cap] of doc.capabilities.entries()) {
    requireCond(typeof cap.capability_key === 'string' && cap.capability_key.length > 0, `capabilities[${idx}].capability_key required`)
    requireCond(!capKeys.has(cap.capability_key), `duplicate capability_key: ${cap.capability_key}`)
    capKeys.add(cap.capability_key)
    requireBilingual(cap.display_name, `capabilities[${idx}].display_name`)
    requireBilingual(cap.summary, `capabilities[${idx}].summary`)
    if (Array.isArray(cap.use_cases)) {
      cap.use_cases.forEach((uc, j) => requireBilingual(uc, `capabilities[${idx}].use_cases[${j}]`))
    }
  }

  requireCond(Array.isArray(doc.records) && doc.records.length > 0, 'snapshot records must be non-empty')
  const seenIds = new Set()
  for (const [idx, rec] of doc.records.entries()) {
    const recKeys = Object.keys(rec)
    for (const k of recKeys) {
      requireCond(PUBLIC_RECORD_ALLOWLIST.has(k), `records[${idx}] disallowed public field: ${k}`)
    }
    requireCond(recKeys.length === PUBLIC_RECORD_ALLOWLIST.size, `records[${idx}] missing required public fields`)
    requireCond(rec.version === actualVersion, `records[${idx}].version != release.version`)
    requireCond(capKeys.has(rec.capability_key), `records[${idx}] unknown capability_key ${rec.capability_key}`)
    requireCond(VALID_SUPPORT_STATUSES.has(rec.support_status), `records[${idx}] invalid support_status ${rec.support_status}`)
    if (rec.support_status === 'supported' || rec.support_status === 'preview' || rec.support_status === 'host_only') {
      requireCond(
        typeof rec.evidence_digest === 'string' && HEX64.test(rec.evidence_digest),
        `records[${idx}] marked ${rec.support_status} without valid evidence_digest`,
      )
    }
    requireBilingual(rec.display_name, `records[${idx}].display_name`)
    requireBilingual(rec.summary, `records[${idx}].summary`)
    if (Array.isArray(rec.examples)) {
      rec.examples.forEach((ex, j) => {
        requireCond(ex && typeof ex === 'object', `records[${idx}].examples[${j}] must be object`)
        requireBilingual(ex.title, `records[${idx}].examples[${j}].title`)
      })
    }
    const idKey = IDENTITY_FIELDS.map((f) => String(rec[f])).join('\x00')
    requireCond(!seenIds.has(idKey), `duplicate record identity in snapshot: ${idKey}`)
    seenIds.add(idKey)
  }

  return doc
}

function projectVersionForWebsite(doc, meta) {
  const capsByKey = new Map(doc.capabilities.map((c) => [c.capability_key, c]))
  const items = Array.from(capsByKey.keys())
    .sort()
    .map((ckey) => {
      const cap = capsByKey.get(ckey)
      const recs = doc.records.filter((r) => r.capability_key === ckey)
      const limitations = Array.from(new Set(recs.flatMap((r) => r.limitations))).sort()
      const examplesMap = new Map()
      let installButtonAllowed = false
      let installArtifactRef = null
      for (const r of recs) {
        if (r.optional_package && r.optional_package.available === true && r.optional_package.artifact_ref) {
          installButtonAllowed = true
          if (!installArtifactRef) installArtifactRef = r.optional_package.artifact_ref
        }
        for (const ex of r.examples || []) {
          examplesMap.set(ex.id, ex)
        }
      }
      const examples = Array.from(examplesMap.values()).sort((a, b) => a.id.localeCompare(b.id))
      const matrix = recs.map((r) => ({
        access_mode: r.access_mode,
        contract_version: r.contract_version,
        delivery_model: r.delivery_model,
        host: r.host,
        interface_tier: r.interface_tier,
        limitations: [...r.limitations],
        operation: r.operation,
        optional_package_available: Boolean(
          r.optional_package && r.optional_package.available === true && r.optional_package.artifact_ref,
        ),
        provider: r.provider,
        support_status: r.support_status,
        target_arch: r.target_arch,
        target_os: r.target_os,
        unsupported_reason: r.unsupported_reason,
      }))
      return {
        anchor: `cap-${ckey}`,
        app_id: cap.app_id,
        capability_key: ckey,
        category: cap.category,
        delivery_model: cap.delivery_model,
        display_name: cap.display_name,
        examples,
        install_artifact_ref: installArtifactRef,
        install_button_allowed: installButtonAllowed,
        legacy_names: [...cap.legacy_names],
        limitations,
        matrix,
        provider: cap.provider,
        studio_search_terms: [...cap.studio_search_terms],
        summary: cap.summary,
        use_cases: [...cap.use_cases],
      }
    })

  return {
    content_sha256: doc.integrity.content_sha256,
    data_class: doc.data_class,
    file_sha256: meta.sha256,
    items,
    label_en: meta.label_en,
    label_zh: meta.label_zh,
    targets: doc.release.targets,
    version: doc.release.version,
  }
}

function atomicWriteFile(filePath, content) {
  fs.mkdirSync(path.dirname(filePath), { recursive: true })
  const tmpPath = path.join(
    path.dirname(filePath),
    `.${path.basename(filePath)}.${process.pid}.${Date.now()}.tmp`,
  )
  try {
    fs.writeFileSync(tmpPath, content, 'utf8')
    fs.renameSync(tmpPath, filePath)
  } catch (err) {
    try {
      fs.rmSync(tmpPath, { force: true })
    } catch {}
    throw err
  }
}

function assertNoSymlinkSegments(baseDir, relPath) {
  const realBase = fs.realpathSync(baseDir)
  const parts = relPath.split(/[\\/]/).filter(Boolean)
  let cur = baseDir
  for (const part of parts) {
    cur = path.join(cur, part)
    let st
    try {
      st = fs.lstatSync(cur)
    } catch {
      throw new AcsCatalogInputError(`missing catalog file: ${cur}`)
    }
    requireCond(!st.isSymbolicLink(), `symlink segment rejected in catalog path: ${cur}`)
  }
  const realTarget = fs.realpathSync(cur)
  requireCond(
    realTarget.startsWith(realBase + path.sep),
    `resolved catalog path escapes pinned dir: ${relPath}`,
  )
  return cur
}

export function loadPinnedCatalogBundle(inputDir) {
  const manifestPath = path.join(inputDir, 'manifest.json')
  const { parsed: manifest } = readStrictJsonFile(manifestPath)
  requireCond(manifest.schema === MANIFEST_SCHEMA, `unexpected manifest schema: ${manifest.schema}`)
  requireCond(Array.isArray(manifest.versions) && manifest.versions.length > 0, 'manifest.versions must be non-empty')

  const seenVersions = new Set()
  const versions = []
  for (const [idx, entry] of manifest.versions.entries()) {
    requireCond(typeof entry.version === 'string' && entry.version.length > 0, `manifest.versions[${idx}].version required`)
    requireCond(!seenVersions.has(entry.version), `duplicate version in manifest: ${entry.version}`)
    seenVersions.add(entry.version)
    requireCond(typeof entry.label_en === 'string' && entry.label_en.trim().length > 0, `manifest.versions[${idx}].label_en required`)
    requireCond(typeof entry.label_zh === 'string' && entry.label_zh.trim().length > 0, `manifest.versions[${idx}].label_zh required`)
    requireCond(typeof entry.sha256 === 'string' && HEX64.test(entry.sha256), `manifest.versions[${idx}].sha256 required and must be 64-char hex`)
    requireCond(typeof entry.file === 'string' && entry.file.length > 0, `manifest.versions[${idx}].file required`)
    requireCond(!path.isAbsolute(entry.file) && !entry.file.includes('..'), `unsafe relative path in manifest: ${entry.file}`)
    const snapPath = assertNoSymlinkSegments(inputDir, entry.file)

    const { raw, parsed } = readStrictJsonFile(snapPath)
    verifyPublicSnapshot(parsed, {
      expectedVersion: entry.version,
      expectedFileSha256: entry.sha256,
      rawBytes: raw,
    })
    versions.push(projectVersionForWebsite(parsed, entry))
  }

  requireCond(seenVersions.has(manifest.default_version), `default_version ${manifest.default_version} missing from manifest.versions`)
  return {
    default_version: manifest.default_version,
    schema: MANIFEST_SCHEMA,
    versions,
  }
}

export function prepareAcsCatalog({ inputDir, outputFile }) {
  const bundle = loadPinnedCatalogBundle(inputDir)
  const ts = `// AUTO-GENERATED by website/scripts/acs-catalog.mjs (PLAN-1465 / ACS-16C). DO NOT EDIT.\n` +
    `export interface BilingualText { en: string; zh: string }\n` +
    `export interface CatalogTarget { target_os: string; target_arch: string; host: string }\n` +
    `export interface CatalogExample { id: string; title: BilingualText; ref: string; contract_version: string; verified: boolean }\n` +
    `export interface CatalogMatrixRow {\n` +
    `  target_os: string; target_arch: string; host: string;\n` +
    `  operation: string; contract_version: string; provider: string; access_mode: string;\n` +
    `  delivery_model: string; interface_tier: string; support_status: string;\n` +
    `  optional_package_available: boolean;\n` +
    `  unsupported_reason: string | null; limitations: string[];\n` +
    `}\n` +
    `export interface CatalogCapabilityItem {\n` +
    `  anchor: string; capability_key: string; display_name: BilingualText; summary: BilingualText;\n` +
    `  category: string; delivery_model: string; provider: string; app_id: string | null;\n` +
    `  legacy_names: string[]; studio_search_terms: string[]; limitations: string[];\n` +
    `  use_cases: BilingualText[]; examples: CatalogExample[];\n` +
    `  install_button_allowed: boolean; install_artifact_ref: string | null;\n` +
    `  matrix: CatalogMatrixRow[];\n` +
    `}\n` +
    `export interface CatalogVersionBundle {\n` +
    `  version: string; label_en: string; label_zh: string; data_class: string;\n` +
    `  file_sha256: string; content_sha256: string;\n` +
    `  targets: CatalogTarget[]; items: CatalogCapabilityItem[];\n` +
    `}\n` +
    `export interface AcsCatalogData {\n` +
    `  schema: string; default_version: string; versions: CatalogVersionBundle[];\n` +
    `}\n\n` +
    `export const ACS_CATALOG: AcsCatalogData = ${JSON.stringify(bundle, null, 2)}\n`

  atomicWriteFile(outputFile, ts)
  return bundle
}
