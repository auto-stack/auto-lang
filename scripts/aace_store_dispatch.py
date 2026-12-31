"""Generate the read-only and navigation boundaries for AACE Store handlers."""
import json
import re


def query_methods(program, call):
    methods = []
    for fn in program.functions:
        if fn.handler or fn.result == "unit" or fn.module.startswith("back."):
            continue
        # Use a fresh frame so a view evaluation cannot commit writes into
        # the model, the DB or the next event. Arguments are typed by Layout.
        args = ["arg(values.next().unwrap())"] * len(fn.params)
        methods.append(f"""
    #[allow(dead_code, unused_mut, unused_variables)]
    fn query_{fn.symbol}(&self, args: Vec<V>) -> V {{
        if args.len() != {len(args)} {{ return V::Null; }}
        let _ck = ("{fn.symbol}", serde_json::to_string(&args).unwrap_or_default());
        if let Some(hit) = self.query_cache.borrow().get(&_ck) {{ return hit.clone(); }}
        let mut values = args.into_iter();
        heap(|a| a.load(&self.model, &self.db));
        let id = {call(fn, args)};
        let _out = heap(|a| {{
            let frame = std::mem::take(a);
            if frame.failed {{ V::Null }} else {{ frame.get(id).cloned().unwrap_or_default() }}
        }});
        self.query_cache.borrow_mut().insert(_ck, _out.clone());
        _out
    }}""")
    return "\n".join(methods)


def route_code(program, call):
    """Dispatch a page Init after its URL is installed, before committing the model."""
    routes = getattr(program, "routes", [])
    if not routes:
        return ("""impl Arena {
    fn route_param(&self, _: &str) -> Option<String> { None }
}""", "", "", "")
    table, init, seen = [], {}, set()
    for path, module in routes:
        if not re.fullmatch(r"/(?:(?::?[a-zA-Z0-9_-]+/)*:?[a-zA-Z0-9_-]+)?", path):
            raise ValueError(f"unsupported route {path!r}")
        shape = re.sub(r":[a-zA-Z0-9_-]+", ":", path)
        if shape in seen:
            raise ValueError(f"ambiguous route {path!r}")
        seen.add(shape)
        keys = re.findall(r":([a-zA-Z0-9_-]+)", path)
        if len(keys) != len(set(keys)):
            raise ValueError(f"duplicate parameter in {path!r}")
        target = json.dumps(module)
        table.append(f"({json.dumps(path)}, {target})")
        fn = program.names.get((module, "Init"))
        if fn and fn.params:
            raise ValueError(f"page {module} Init requires arguments")
        init[target] = call(fn, []) + ";" if fn else ""
    if "/" not in seen:
        raise ValueError("missing root route")
    support = """
fn resolve_route(path: &str) -> Option<(&'static str, V)> {
    const ROUTES: &[(&str,&str)] = &[__ROUTES__];
    'route: for &(pattern, module) in ROUTES {
        let mut parts = path.split('/');
        let mut args = json!({});
        for segment in pattern.split('/') {
            let Some(part) = parts.next() else { continue 'route; };
            if let Some(param) = segment.strip_prefix(':') {
                if part.is_empty() { continue 'route; }
                args[param] = V::String(part.to_owned());
            } else if part != segment {
                continue 'route;
            }
        }
        if parts.next().is_none() { return Some((module, args)); }
    }
    None
}
impl Arena {
    fn route_param(&self, key: &str) -> Option<String> {
        resolve_route(&self.route)?.1[key].as_str().map(str::to_owned)
    }
}
""".replace("__ROUTES__", ",".join(table))
    begin = """let mut next_route = self.route.clone();
        heap(|a| a.route = next_route.clone());"""
    # Bound recursive redirects. A failed route rolls back the whole dispatch.
    dispatch = """
            let mut mount = _initial;
            let mut redirects = 0;
            loop {
                // Switching parameters inside a mounted page is an update.
                // Its handler refreshes the contents and must not run Init twice.
                let active = resolve_route(&next_route).map(|(name, _)| name);
                let mounting = mount;
                if let Some(url) = heap(|a| a.navigate.take()) {
                    next_route = url;
                } else if !mount { break; }
                mount = false;
                redirects += 1;
                let Some((module, _)) = resolve_route(&next_route) else {
                    heap(|a| a.failed = true);
                    break;
                };
                if redirects > 16 {
                    heap(|a| a.failed = true);
                    break;
                }
                heap(|a| a.route = next_route.clone());
                if !mounting && active == Some(module) { break; }
                match module {
                    __INIT__
                    _ => unreachable!(),
                }
                if heap(|a| a.failed) { break; }
            }""".replace("__INIT__", "\n".join(
        f"{target} => {{ {body} }}," for target, body in init.items()))
    return support, begin, dispatch, "self.route = next_route;"
