"""Validate the native Linux exit audit before comparing guest stderr."""
import re

# Same order as collections-runtime's exit audit. Only four measured bytes
# vary between processes. Retain every counter, the text summary and the guest
# transcript; the receipt commits to the *original* streams, including samples.
FIELDS = (
    'process_private_base process_private_end process_commit_peak process_commit_delta '
    'process_sample_ok live bytes guest peak allocs frees invalid arena_live arena_commit '
    'arena_peak arena_invalid registered_bytes managed_commit_peak text_metadata'
).split()
FOOTERS = (
    ('SUMMARY', 'attempts allocs frees live live_bytes peak'),
    ('FREESTAT', 'free_attempts frees_ok invalid'),
    ('EPOCH', 'calls rollbacks'),
)


def counters(line, tag, names):
    labels = names.split()
    match = re.fullmatch(tag + ''.join(' ' + k + r'=(0|[1-9][0-9]{0,19})' for k in labels), line)
    if not match or any(int(v) >= 2**64 for v in match.groups()):
        raise ValueError('invalid native counter line: ' + tag)
    return dict(zip(labels, map(int, match.groups())))


def checked_stderr(raw, *, required=False, case=None):
    """Check Linux physical samples and ownership (ac_mn/collections.rs)."""
    if not required and case is None and b'MN-COLL ' not in raw:
        return raw
    prefix, marker, audit = raw.partition(b'MN-COLL ')
    if not marker or not audit.endswith(b'\n') or (prefix and not prefix.endswith(b'\n')):
        raise ValueError('missing or truncated MN-COLL audit')
    lines = (marker + audit[:-1]).decode('ascii').split('\n')
    if len(lines) != len(FIELDS) + len(FOOTERS):
        raise ValueError('incomplete or duplicate MN-COLL audit')
    counts = {}
    for key, line in zip(FIELDS, lines):
        counts.update(counters(line, 'MN-COLL', key))
    text, free, _ = [counters(line, *fmt) for fmt, line in zip(FOOTERS, lines[len(FIELDS):])]
    base, end, peak, delta, ok = (counts[key] for key in FIELDS[:5])
    if (ok != 1 or not base or not end or base % 4096 or end % 4096
            or peak != max(base, end) or delta != peak - base or delta > 128 << 20):
        raise ValueError('native process memory observation')
    zero = ('live', 'bytes', 'guest', 'invalid', 'arena_live', 'arena_commit', 'arena_invalid',
            'text_metadata', 'registered_bytes')
    if (any(counts[k] for k in zero) or counts['allocs'] != counts['frees']
            or text['allocs'] != text['frees'] or text['live'] or text['live_bytes']
            or free['invalid'] or free['frees_ok'] != text['frees']):
        raise ValueError('native resource leak or invalid release')
    if (any(counts[k] > 32 << 20 for k in ('peak', 'arena_peak', 'managed_commit_peak'))
            or text['peak'] > 8 << 20):
        raise ValueError('native execution memory cap')
    if case is not None:
        prefix = normalized_trace(case, prefix.decode('ascii'), text['allocs'], text['frees']).encode()
    for i, key in enumerate(FIELDS[:4]):
        lines[i] = f'MN-COLL {key}=<sample>'
    return prefix + ('\n'.join(lines) + '\n').encode()


def normalized_trace(case_name: str, trace: str, allocs: int, frees: int) -> str:
    """Validate text-runtime/src/lib.rs events against the two ASCII transactions.

    allocs/frees are from the text SUMMARY, not the collection counters. Only
    verified ephemeral port observations become 48 (ASCII zero). All other
    bytes, including the order and lengths of all events, remain significant.
    """
    def check(ok, what):
        if not ok:
            raise ValueError(f'{case_name}: invalid text trace ({what})')

    http = case_name == 'net_http_loopback'
    check(http or case_name == 'core_file_ops', 'unknown case')
    check(type(allocs) is int and type(frees) is int and allocs == frees > 0, 'SUMMARY')
    check(isinstance(trace, str) and trace.endswith('\n') and trace.isascii(), 'encoding or final LF')
    lines = trace[:-1].split('\n')
    # Only these events occur for the two ASCII probes. No signed, padded,
    # duplicate or reordered fields. Zero-byte text does not receive an id.
    number = r'(0|[1-9][0-9]{0,8})'
    live, issued, pending = set(), 0, None
    points, reads = [], []
    for pos, line in enumerate(lines):
        if pending:
            check(line == pending, f'expected {pending} on line {pos+1}')
            pending = None
        if m := re.fullmatch(r'(LIT|CLONE|FROMCHAR) len=' + number, line):
            op, size = m[1], int(m[2])
            check(size <= 34, 'allocation length')
            if op == 'FROMCHAR':
                check(size == 1 and pos and lines[pos-1].startswith('FROM-CP cp='), 'FROMCHAR')
            if size:
                pending = f'{op} id={issued+1}'
        elif m := re.fullmatch('CONCAT a=' + number + ' b=' + number, line):
            check(int(m[2]) > 0 and int(m[1])+int(m[2]) <= 34, 'concatenation')
            pending = f'CONCAT id={issued+1}'
        elif m := re.fullmatch(r'(LIT|CLONE|FROMCHAR|CONCAT|FREE) id=' + number, line):
            op, ident = m[1], int(m[2])
            if op == 'FREE':
                check(ident in live, 'release of non-live id')
                live.remove(ident)
            else:
                check(pos and lines[pos-1].startswith(op + (' a=' if op == 'CONCAT' else ' len='))
                      and not lines[pos-1].endswith(' len=0'), 'unpaired allocation')
                issued += 1
                check(ident == issued, 'allocation id')
                live.add(ident)
        elif m := re.fullmatch('TEXT-SCALARS n=' + number, line):
            check(int(m[1]) <= 34, 'scalar count')
        elif m := re.fullmatch('SLICE s=' + number + ' e=' + number + ' len=' + number, line):
            start, end, length = map(int, m.groups())
            check(start < end <= 34 and length == end-start, 'ASCII slice')
            pending = f'CLONE len={length}'
        elif m := re.fullmatch('FROM-CP cp=' + number, line):
            check(32 <= int(m[1]) < 127, 'codepoint')
            points.append((pos, chr(int(m[1]))))
            pending = 'FROMCHAR len=1'
        elif m := re.fullmatch('CHAR-AT i=' + number + ' v=' + number, line):
            check(32 <= int(m[2]) < 127, 'character')
            reads.append((pos, int(m[1]), chr(int(m[2]))))
        else:
            check(False, f'unrecognized event on line {pos+1}')
    check(not pending and not live and issued == allocs, 'incomplete ownership or operation')

    cp = ''.join(ch for _, ch in points)
    expected = []

    port_reads = set()

    def scan(text, start=0, port_at=None, reverse=False):
        order = range(len(text)-1, -1, -1) if reverse else range(len(text))
        for i in order:
            if port_at is not None and port_at <= i < port_at+5:
                port_reads.add(len(expected))
            expected.append((start+i, text[i]))

    def lowercase(text):
        # Each lookup reads the uppercase alphabet through the first match.
        alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'
        for i, ch in enumerate(text):
            expected.append((i, ch))
            scan(alphabet[:alphabet.index(ch)+1] if ch in alphabet else alphabet)

    if not http:
        check(cp == 'oldnew', 'file reads')
        for text in ('old', 'old', 'new', 'new'):
            scan(text)
    else:
        # This VM assigns five-digit ephemeral ports. Look up AUTO_TEST_PORT,
        # parse and then encode the same port in the request Host field.
        port = cp[:5]
        check(re.fullmatch('[1-9][0-9]{4}', port) and int(port) <= 65535, 'port')
        check(cp == port*2 + 'Content-Length5Connectionclosehello', 'port or response')
        host = '127.0.0.1'
        authority = host + ':' + port
        url = 'http://' + authority + '/'
        scan('AUTO_TEST_PORT')
        scan('AUTO_TEST_PORT')
        scan('GET')
        for _ in range(3):
            scan(url, port_at=17)
        scan('http:')
        scan('http:/')
        scan('http')
        lowercase('http')
        scan('//', 5)
        scan(authority + '/', 7, port_at=10)
        scan(authority, 7, port_at=10, reverse=True)
        scan(host[0], 7)
        scan(host + ':', 7)
        scan(port, 17, port_at=0)
        scan(host, 7)
        lowercase(host)
        for text in ('/', 'GET', '/', ' HTTP/1.1', 'Host: '):
            scan(text)
        scan(authority, port_at=10)
        scan('Connection: close')
        scan('Accept-Encoding: identity')
        lowercase('GET')
        scan('Content-Length')
        lowercase('Content-Length')
        scan('5')
        scan('Connection')
        lowercase('Connection')

    check([(idx, ch) for _, idx, ch in reads] == expected, 'character data or index')
    if http:
        for pos, _ in points[:10]:
            lines[pos] = 'FROM-CP cp=48'
        # In the validated access sequence the five port digits are read
        # at URL offsets 17..21 or Host offsets 10..14. Mark positions using
        # the grammar, never a global digit substitution.
        for i in port_reads:
            pos, idx, _ = reads[i]
            lines[pos] = f'CHAR-AT i={idx} v=48'
    return '\n'.join(lines) + '\n'
