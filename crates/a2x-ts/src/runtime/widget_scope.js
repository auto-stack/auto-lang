const _widgetModuleConstants = new Map();
const _widgetConsoleLines = [];
let _widgetHostStorage;

// PLAN-1350: a host-resolved Web call (`use.web <fn> from "<path>"`). The
// checked JS widget host registers each Web export under its call symbol
// (`globalThis.__a2xWebImports[symbol] = fn`); the emitted fragment passes
// already-marshalled values (text as a JS string, booleans, integers) and
// the export's value comes back — a Promise for an asynchronous export,
// which the fragment yields to the suspending widget host. A call the host
// did not bind is a named trap, never a silent success.
function a2x_web_call(symbol, args) {
  const imports = globalThis.__a2xWebImports;
  const callee = imports == null ? undefined : imports[symbol];
  if (typeof callee !== 'function') {
    _trap('Internal', 'web import `' + symbol + '` is not bound by the widget host');
  }
  return callee.apply(null, args);
}

// An asynchronous Web call settles to a host outcome the suspending widget
// host only has to await and send back. The runtime — not the host — turns a
// rejected export into a named trap, so a rejection can never be mistaken
// for a value, swallowed by a language `try`, or delivered late.
function a2x_web_settle(outcome) {
  return Promise.resolve(outcome).then(
    (value) => ({ ok: true, value }),
    (error) => ({ ok: false, error }),
  );
}

function a2x_web_take(settled) {
  if (settled == null || typeof settled !== 'object' || !('ok' in settled)) {
    _trap('Internal', 'web call settled without a host outcome');
  }
  if (!settled.ok) {
    const reason = settled.error;
    const text = reason != null && reason.message !== undefined ? reason.message : reason;
    _trap('Internal', 'web call rejected: ' + String(text));
  }
  return settled.value;
}

function a2x_widget_host_call(symbol, ...args) {
  const host = globalThis.__a2xWidgetHost;
  switch (symbol) {
    case 'auto.widget.console.log.v1': {
      if (host && typeof host.console_log === 'function') {
        host.console_log(String(args[0] ?? ''));
        return 0;
      }
      _widgetConsoleLines.push(String(args[0] ?? ''));
      if (_widgetConsoleLines.length > 500) _widgetConsoleLines.shift();
      return 0;
    }
    case 'auto.widget.console.lines.v1': {
      if (host && typeof host.console_lines === 'function') {
        return String(host.console_lines() ?? '');
      }
      const take = Math.min(200, _widgetConsoleLines.length);
      const out = [];
      for (let i = _widgetConsoleLines.length - 1; i >= _widgetConsoleLines.length - take; i--) {
        out.push(_widgetConsoleLines[i]);
      }
      return out.join('\n');
    }
    case 'auto.widget.console.clear.v1': {
      if (host && typeof host.console_clear === 'function') {
        host.console_clear();
        return 0;
      }
      _widgetConsoleLines.length = 0;
      return 0;
    }
  }
  const map = {
    'auto.widget.editor.text.v1': 'code_editor_text',
    'auto.widget.editor.set-text.v1': 'code_editor_set_text',
    'auto.widget.editor.cursor-line.v1': 'code_editor_cursor_line',
    'auto.widget.editor.cursor-col.v1': 'code_editor_cursor_col',
    'auto.widget.editor.selection-len.v1': 'code_editor_selection_len',
    'auto.widget.editor.undo.v1': 'code_editor_undo',
    'auto.widget.editor.redo.v1': 'code_editor_redo',
    'auto.widget.editor.select-all.v1': 'code_editor_select_all',
    'auto.widget.editor.cut.v1': 'code_editor_cut',
    'auto.widget.editor.copy.v1': 'code_editor_copy',
    'auto.widget.editor.paste.v1': 'code_editor_paste',
    'auto.widget.editor.fold-toggle.v1': 'code_editor_fold_toggle',
    'auto.widget.editor.fold-hidden-count.v1': 'code_editor_fold_hidden_count',
    'auto.widget.editor.edit.v1': 'code_editor_edit',
    'auto.widget.editor.delta.v1': 'code_editor_delta',
    'auto.widget.editor.load-file.v1': 'code_editor_load_file',
    'auto.widget.editor.save.v1': 'code_editor_save',
    'auto.widget.editor.set-cursor.v1': 'code_editor_set_cursor',
    'auto.widget.editor.find.v1': 'code_editor_find',
    'auto.widget.editor.reveal-range.v1': 'code_editor_reveal_range',
    'auto.widget.diff.snapshots.v1': 'diff_snapshots',
    'auto.widget.scroll.to.v1': 'scroll_to',
    'auto.widget.shell.add-recent.v1': 'shell_add_recent',
    'auto.widget.clipboard.set-text.v1': 'clipboard_set_text',
    'auto.widget.explorer.ape-preview-catalog.v1': 'explorer_ape_preview_catalog',
    'auto.widget.explorer.ape-preview-render.v1': 'explorer_ape_preview_render',
    'auto.widget.explorer.ape-preview-cancel.v1': 'explorer_ape_preview_cancel',
    'auto.widget.frame.begin-ms.v1': 'frame_begin_ms',
    'auto.widget.frame.present-ms.v1': 'frame_present_ms',
    'auto.widget.fs.tree.v1': 'fs_tree',
    'auto.widget.fs.join.v1': 'fs_join',
    'auto.widget.file.exists.v1': 'file_exists',
    'auto.widget.file.read-text.v1': 'file_read_text',
    'auto.widget.file.write-text.v1': 'file_write_text',
    'auto.widget.env.get.v1': 'env_get',
    'auto.widget.process.exit.v1': 'process_exit',
  };
  // PLAN-1605: non-raising unavailable fallback when no explorer preview host is attached.
  if (symbol === 'auto.widget.explorer.ape-preview-catalog.v1') {
    return typeof host?.explorer_ape_preview_catalog === 'function'
      ? String(host.explorer_ape_preview_catalog() ?? '')
      : '{"ok":false,"status":"unavailable","plugins":[]}';
  }
  if (symbol === 'auto.widget.explorer.ape-preview-render.v1') {
    return typeof host?.explorer_ape_preview_render === 'function'
      ? String(host.explorer_ape_preview_render(...args) ?? '')
      : '{"ok":false,"status":"unavailable","err":"preview host unavailable"}';
  }
  if (symbol === 'auto.widget.explorer.ape-preview-cancel.v1') {
    return typeof host?.explorer_ape_preview_cancel === 'function'
      ? Boolean(host.explorer_ape_preview_cancel(args[0]))
      : false;
  }
  // PLAN-1155：宿主存储在无宿主附着时走进程内回退图（console 回退同款），
  // 不 trap——读取未写的键回空串，与宿主口径一致。
  if (symbol === 'auto.widget.storage.get.v1' || symbol === 'auto.widget.storage.set.v1') {
    const storage = (_widgetHostStorage ??= new Map());
    if (typeof host?.storage_get === 'function' && typeof host?.storage_set === 'function') {
      return symbol.endsWith('.get.v1')
        ? String(host.storage_get(String(args[0] ?? '')) ?? '')
        : (host.storage_set(String(args[0] ?? ''), String(args[1] ?? '')), 0);
    }
    const key = String(args[0] ?? '');
    if (symbol.endsWith('.get.v1')) {
      return String(storage.get(key) ?? '');
    }
    storage.set(key, String(args[1] ?? ''));
    return 0;
  }
  if (symbol === 'auto.widget.time.now-sec.v1') {
    if (typeof host?.time_now_sec === 'function') {
      return host.time_now_sec() | 0;
    }
    return Math.floor(Date.now() / 1000);
  }
  if (symbol === 'auto.widget.time.now-ms.v1') {
    if (typeof host?.time_now_ms === 'function') {
      return host.time_now_ms() | 0;
    }
    return Date.now() & 0x7fffffff;
  }
  const fnName = map[symbol];
  const target = (host && fnName && typeof host[fnName] === 'function')
    ? host[fnName].bind(host)
    : (fnName && typeof globalThis[fnName] === 'function')
      ? globalThis[fnName]
      : null;
  if (!target) {
    _trap('Internal', `widget.host: provider is unavailable for ${symbol}`);
  }
  return target(...args);
}

function a2x_widget_uuid() {
  const crypto = globalThis.crypto;
  if (typeof crypto?.randomUUID !== 'function') {
    _trap('Internal', 'widget.identity: UUID provider is unavailable');
  }
  return a2x_str_to_owned(a2x_str_lit(crypto.randomUUID()));
}

function a2x_widget_global_init(symbol, value, text) {
  if (_widgetModuleConstants.has(symbol)) {
    _trap('Internal', `module constant ${symbol} was initialized twice`);
  }
  // Snapshot text as bytes owned by the factory. The per-frame text ledger
  // can release the initializer's temporary without invalidating the cell.
  _widgetModuleConstants.set(symbol, text ? a2x_str_to_borrowed(value).slice() : value);
  return 0;
}

function a2x_widget_global_get(symbol, owned) {
  if (!_widgetModuleConstants.has(symbol)) {
    _trap('Internal', `module constant ${symbol} was read before initialization`);
  }
  const value = _widgetModuleConstants.get(symbol);
  return owned ? a2x_str_clone(value) : value;
}

function a2x_widget_begin_frame(budget = A2X_DEFAULT_BUDGET) {
  _RT.budget_left = budget;
}

function a2x_widget_work_budget() {
  return _RT.budget_left;
}

function a2x_widget_step(held, run) {
  const first = _RT.next_id;
  const step = run();
  if (!step.done) {
    for (let id = first; id < _RT.next_id; id++) {
      const text = _RT.live_strs.get(id);
      if (text !== undefined) held.add(text);
    }
  }
  return step;
}

function a2x_widget_copy_state(value) {
  const copies = new Map();
  const pending = [];
  function copy(item) {
    if (item === null || typeof item !== 'object' || ArrayBuffer.isView(item)) return item;
    if (copies.has(item)) return copies.get(item);
    a2x_bill(1);
    if (item instanceof A2xOwnedStr) {
      const text = a2x_str_clone(item);
      copies.set(item, text);
      return text;
    }
    const target = Array.isArray(item) ? new Array(item.length) : Object.create(Object.getPrototypeOf(item));
    copies.set(item, target);
    pending.push([item, target]);
    return target;
  }
  const root = copy(value);
  while (pending.length !== 0) {
    const [source, target] = pending.pop();
    for (const [key, item] of Object.entries(source)) {
      Object.defineProperty(target, key, { value: copy(item), enumerable: true, writable: true, configurable: true });
    }
  }
  return root;
}

function a2x_widget_keep_models(models) {
  // Checked model records and collections can share values. Visit each object
  // once, and release only text owned by this factory's ledger.
  const retained = new Set();
  const pending = Array.from(models);
  while (pending.length !== 0) {
    const value = pending.pop();
    if (value === null || typeof value !== 'object' || retained.has(value)) continue;
    retained.add(value);
    if (value instanceof A2xOwnedStr || ArrayBuffer.isView(value)) continue;
    for (const child of Object.values(value)) pending.push(child);
  }
  for (const owned of _RT.live_strs.values()) {
    if (!retained.has(owned)) a2x_str_free(owned);
  }
  // The embedded program uses the ledger to enforce ownership, without
  // retaining a trace of every text released by prior view updates.
  _RT.freed_strs.length = 0;
}
