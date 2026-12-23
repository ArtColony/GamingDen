#!/usr/bin/env python3
"""tests/contracts.py: do docs/contracts/*.md and the code name the same things?

    python3 tests/contracts.py [--root DIR] [-v]

Compares, in both directions:

  operators   runtime section 5            host/src/runtime.rs, and the stand-ins of sdk/base.ps
  services    runtime sections 3 and 5     host/src/services.rs (SERVICES, Services::start)
  commands    runtime section 10           host/src/cli.rs (main, parse, memory)
  manifests   runtime section 7,           host/src/manifest.rs (load_package); for what the host
              pkboardgame 2, social 1, 6   does not read, the packages in this repository

It reads source text, so nothing has to be built. Something it cannot read (a renamed
function, a match arm of another shape, an empty list) is a failure and not an empty set:
teach the check the new shape. Only names are compared, not stack effects, payload keys or
meaning. Exit status 0 only when everything agrees.
"""

import argparse
import re
import sys
from pathlib import Path


class Unreadable(Exception):
    """The source no longer has the shape this check reads."""


# ---- Rust ------------------------------------------------------------------

RUST_TOKEN = re.compile(
    r'(?P<comment>//[^\n]*|/\*.*?\*/)'
    r'|(?P<string>\br(?P<h>#*)".*?"(?P=h)|"(?:\\.|[^"\\])*"|\'(?:\\[^\n]{1,8}?|[^\'\\\n])\')', re.S)


class Rust:
    """A piece of Rust. `code` has its comments blanked; `bare` also has its string and
    character literals replaced by underscores. Offsets are the same in both, so brackets are matched in
    `bare` and names are read from `code`."""

    def __init__(self, code, bare, where):
        self.code, self.bare, self.where = code, bare, where

    @classmethod
    def read(cls, path, where):
        def blank(text, filler=' '):
            return re.sub(r'[^\n]', filler, text)
        source = path.read_text(encoding='utf-8')
        code = RUST_TOKEN.sub(lambda m: blank(m[0]) if m['comment'] else m[0], source)
        bare = RUST_TOKEN.sub(lambda m: blank(m[0], ' ' if m['comment'] else '_'), source)
        whole = cls(code, bare, where)
        # Test modules use invented names; they are not the host.
        while (m := re.search(r'#\[cfg\(test\)\]\s*mod \w+\s*\{', whole.bare)):
            end = whole.close(m.end() - 1) + 1
            whole.code = whole.code[:m.start()] + whole.code[end:]
            whole.bare = whole.bare[:m.start()] + whole.bare[end:]
        return whole

    def close(self, start):
        """Offset of the bracket that closes the one at `start`."""
        depth = 0
        for i in range(start, len(self.bare)):
            depth += (self.bare[i] in '([{') - (self.bare[i] in ')]}')
            if depth == 0:
                return i
        raise Unreadable(f'{self.where}: unbalanced brackets')

    def block(self, head):
        """The braces that follow the only match of the regular expression `head`."""
        found = list(re.finditer(head, self.bare))
        if len(found) != 1:
            raise Unreadable(f'{self.where}: expected one {head!r}, found {len(found)}')
        start = self.bare.find('{', found[0].end())
        if start < 0:
            raise Unreadable(f'{self.where}: no block after {head!r}')
        end = self.close(start)
        return Rust(self.code[start + 1:end], self.bare[start + 1:end], self.where)

    def function(self, name):
        return self.block(rf'\bfn {name}\b')

    def arms(self):
        """The patterns of a match block (its body), as source text."""
        patterns, i, start = [], 0, 0
        while i < len(self.bare):
            if self.bare[i] in '([{':
                i = self.close(i)
            elif self.bare.startswith('=>', i):
                patterns.append(' '.join(self.code[start:i].split()))
                i += 2
                while i < len(self.bare) and self.bare[i].isspace():
                    i += 1
                if self.bare[i:i + 1] == '{':
                    i = self.close(i) + 1
                else:
                    while i < len(self.bare) and self.bare[i] != ',':
                        i = self.close(i) + 1 if self.bare[i] in '([{' else i + 1
                while i < len(self.bare) and (self.bare[i].isspace() or self.bare[i] == ','):
                    i += 1
                start = i
                continue
            i += 1
        return patterns


NAMES = r'"[^"]+"(?: ?\| ?"[^"]+")*'


def quoted(text):
    return re.findall(r'"([^"]+)"', text)


def literal_arms(match):
    """The strings a `match text { "a" => ..., "b" | "c" => ..., other => ... }` accepts."""
    out = set()
    for pattern in match.arms():
        if re.fullmatch(NAMES, pattern):
            out.update(quoted(pattern))
        elif not re.fullmatch(r'\w+(?: if \w+\.starts_with\("--"\))?', pattern):
            raise Unreadable(f'{match.where}: cannot read the match arm {pattern!r}')
    return out


def code_operators(root):
    out = set()
    for path in sorted((root / 'host/src').glob('*.rs')):
        where = f'host/src/{path.name}'
        rust = Rust.read(path, where)
        for m in re.finditer(r'\bregister_operator\s*\(\s*(?:"([^"]+)")?', rust.code):
            if not m[1]:
                raise Unreadable(f'{where}: register_operator without a literal name')
            out.add(m[1])
    return out


def standin_operators(root):
    text = (root / 'sdk/base.ps').read_text(encoding='utf-8')
    return set(re.findall(r'/(gd\.[\w.-]+)\s*\{', re.sub(r'%[^\n]*', '', text)))


def code_services(root):
    """(services the host grants, `service op` pairs it answers)"""
    rust = Rust.read(root / 'host/src/services.rs', 'host/src/services.rs')
    granted = re.search(r'\bconst SERVICES\b[^=]*=\s*\[([^\]]*)\]', rust.code)
    if not granted:
        raise Unreadable(f'{rust.where}: no SERVICES list')
    pair = rf'\( ?"([^"]+)", ?({NAMES}) ?,? ?\)'
    ops = set()
    for pattern in rust.function('start').block(r'\bmatch \(service, op\)').arms():
        if re.fullmatch(rf'{pair}(?: ?\| ?{pair})*', pattern):
            for service, names in re.findall(pair, pattern):
                ops.update(f'{service} {op}' for op in quoted(names))
        elif pattern != '_':
            raise Unreadable(f'{rust.where}: cannot read the match arm {pattern!r}')
    return set(quoted(granted[1])), ops


def code_commands(root):
    """(commands and `memory` subcommands, options)"""
    rust = Rust.read(root / 'host/src/cli.rs', 'host/src/cli.rs')
    main, memory = rust.function('main'), rust.function('memory')
    words = literal_arms(main.block(r'\bmatch mode\.as_str\(\)'))
    for names in re.findall(rf'matches!\(mode\.as_str\(\), ({NAMES})\)', main.code):
        words.update(quoted(names))
    subcommands = re.search(rf'matches!\(op, ({NAMES})\)', memory.code)
    if not subcommands:
        raise Unreadable(f'{rust.where}: no list of memory subcommands')
    words.update(f'memory {name}' for name in quoted(subcommands[1]))
    words |= literal_arms(rust.function('parse').block(r'\bmatch arg\.as_str\(\)'))
    options = {w for w in words if w.startswith('-')}
    return words - options, options


def code_manifest_fields(root):
    """The `table.key` pairs that load_package reads."""
    rust = Rust.read(root / 'host/src/manifest.rs', 'host/src/manifest.rs')
    fn = rust.function('load_package')

    def unreadable(what):
        return Unreadable(f'{rust.where}: cannot read {what!r} in load_package')

    # The two places where a lookup is by the variable `key`: in the closure req_str, whose
    # calls name the keys, and in a loop over a literal list. Anywhere else is unreadable.
    by_name = []  # (start, end, keys)
    for m in re.finditer(r'\blet req_str = [^{]*|\bfor key in \[([^\]]*)\]\s*', fn.code):
        by_name.append((m.end(), fn.close(m.end()), quoted(m[1] or '')))
    tables, current, fields = {}, None, set()
    step = re.compile(
        r'let (?:Some\()?(?P<var>\w+)\)? = table\s*\.get\("(?P<table>[^"]+)"\)'
        r'|\breq_str\((?P<required>[^)]*)\)'
        r'|\b(?P<on>\w+)\s*(?:\.get\((?P<key>[^)]*)\)|\.contains_key\b|\[)')
    for m in step.finditer(fn.code):
        if m['table']:
            current = tables[m['var']] = m['table']
        elif m['required'] is not None:
            if not re.fullmatch(r'"[^"]+"', m['required']):
                raise unreadable(m[0])
            fields.add('package.' + m['required'].strip('"'))
        elif m['key'] is None:  # another way to look a key up; other values may be indexed
            if m['on'] == 'table' or m['on'] in tables:
                raise unreadable(m[0])
        elif m['on'] == 'table':
            raise unreadable(m[0])
        else:
            # A name that is not one of the tables is a closure argument: the table read last.
            keys = quoted(m['key'])
            if not re.fullmatch(r'"[^"]+"', m['key']):
                keys = next((k for start, end, k in by_name if start < m.start() < end), None)
                if m['key'] != 'key' or keys is None:
                    raise unreadable(m[0])
            fields.update(f"{tables.get(m['on'], current)}.{key}" for key in keys)
    return fields


# ---- manifests ---------------------------------------------------------------

def toml_fields(text, where):
    """The `table.key` pairs (and `table.key.key` of an inline table) of the simple TOML
    that manifests use: one key to a line."""
    out, table = set(), None
    for line in text.splitlines():
        line = re.sub(r'("[^"]*")|#.*', lambda m: m[1] or '', line).strip()
        if not line:
            continue
        head, pair = re.fullmatch(r'\[([\w-]+)\]', line), re.fullmatch(r'([\w-]+)\s*=\s*(.+)', line)
        if head:
            table = head[1]
        elif pair and table:
            field = f'{table}.{pair[1]}'
            out.add(field)
            if pair[2].startswith('{') and field != 'requires.packages':  # its keys are package ids
                out.update(f'{field}.{key}' for key in re.findall(r'[{,]\s*([\w-]+)\s*=', pair[2]))
        else:
            raise Unreadable(f'{where}: cannot read the line {line!r}')
    return out


def shipped_manifest_fields(root):
    out = set()
    for path in [root / 'manifest.toml'] + sorted(
            p for d in ('games', 'personas', 'rooms', 'themes', 'policies') for p in (root / d).glob('*/manifest.toml')):
        out |= toml_fields(path.read_text(encoding='utf-8'), path.relative_to(root))
    return out


# ---- contracts ---------------------------------------------------------------

class Contract:
    def __init__(self, root, name):
        self.where = f'docs/contracts/{name}.md'
        self.text = (root / self.where).read_text(encoding='utf-8')

    def section(self, number):
        m = re.search(rf'^## {number}\. .*?(?=^## |\Z)', self.text, re.M | re.S)
        if not m:
            raise Unreadable(f'{self.where}: no section {number}')
        return m[0]

    def fenced(self, number, language):
        return re.findall(rf'^```{language}\n(.*?)^```', self.section(number), re.M | re.S)

    def table(self, number, first):
        """The rows of the tables in a section whose first column is headed `first`."""
        rows, wanted, inside = [], False, False
        for line in self.section(number).splitlines():
            if not line.startswith('|'):
                inside = False
                continue
            cells = [c.strip() for c in re.split(r'(?<!\\)\|', line)[1:-1]]
            if not inside:
                inside, wanted = True, cells[0] == first
            elif wanted and not re.fullmatch(r'[:-]+', cells[0]):
                rows.append(cells)
        if not rows:
            raise Unreadable(f'{self.where}: section {number} has no table headed {first!r}')
        return rows


def ticked(cell):
    return re.findall(r'`([^`]+)`', cell)


def contract_services(runtime):
    """(services, services marked test only, `service op` pairs) of the section 5 table"""
    services, test_only, ops, service = set(), set(), set(), None
    for cells in runtime.table(5, 'Service'):
        if cells[0]:
            service = ticked(cells[0])[0]
            services.add(service)
            if 'test only' in cells[0]:
                test_only.add(service)
        ops.update(f'{service} {op}' for op in ticked(cells[1]))
    return services, test_only, ops


OPTION = r'(?<![\w-])--?[A-Za-z][\w-]*'


def contract_commands(runtime):
    """(commands, options): the synopsis of section 10 and its option table"""
    commands, options = set(), set()
    for line in '\n'.join(runtime.fenced(10, 'sh')).splitlines():
        line = line.split('#')[0]
        m = re.match(r'gdhost (?:(memory) )?([a-z|]+)', line)
        if m:
            commands.update(f'memory {w}' if m[1] else w for w in m[2].split('|'))
            commands.update([m[1]] if m[1] else [])
        options.update(re.findall(OPTION, line))
    for cells in runtime.table(10, 'Option'):
        for text in ticked(cells[0]):
            options.update(re.findall(OPTION, text))
    return commands, options


def contract_manifest_fields(runtime, games, social):
    out = set()
    for contract, number in ((runtime, 7), (games, 2), (social, 1), (social, 6)):
        fields = set()
        for block in contract.fenced(number, 'toml'):
            fields |= toml_fields(block, contract.where)
        if not fields:  # written in a sentence: `[room] residents = [...]`, `theme = "den"`
            spans = re.findall(r'`(?:\[([\w-]+)\]\s+)?([\w-]+) = [^`]*`', contract.section(number))
            table = None
            for head, key in spans:
                table = head or table
                if table and f'package.{key}' not in out:
                    fields.add(f'{table}.{key}')
        if not fields:
            raise Unreadable(f'{contract.where}: section {number} lists no manifest fields')
        out |= fields
    return out


def contract_host_fields(runtime):
    """The fields of section 7 that the host reads: all but the lines that say otherwise."""
    lines = '\n'.join(runtime.fenced(7, 'toml')).splitlines()
    return toml_fields('\n'.join(l for l in lines if 'the host does not check it' not in l), runtime.where)


# ---- the comparison ------------------------------------------------------------

def checks(root):
    """(title, names in the contract, names in the code, where the code is), one at a time"""
    runtime, games, social = (Contract(root, n) for n in ('runtime', 'pkboardgame', 'social'))

    def operators():
        return {ticked(cells[0])[0] for cells in runtime.table(5, 'Operator')}

    def granted():
        services, test_only, _ = contract_services(runtime)
        return services - test_only

    def config_services():
        m = re.search(r'/services \[([^\]]*)\]', runtime.section(3))
        return set(re.findall(r'/([\w-]+)', m[1])) if m else set()

    cli, services = 'host/src/cli.rs', 'host/src/services.rs'
    yield 'native operators (runtime 5)', operators, lambda: code_operators(root), 'host/src'
    yield 'operator stand-ins (runtime 5)', operators, lambda: standin_operators(root), 'sdk/base.ps'
    yield 'services (runtime 5)', granted, lambda: code_services(root)[0], services
    yield 'services (runtime 3, config)', config_services, lambda: code_services(root)[0], services
    yield 'service ops (runtime 5)', lambda: contract_services(runtime)[2], lambda: code_services(root)[1], services
    yield 'commands (runtime 10)', lambda: contract_commands(runtime)[0], lambda: code_commands(root)[0], cli
    yield 'options (runtime 10)', lambda: contract_commands(runtime)[1], lambda: code_commands(root)[1], cli
    # Two comparisons, so that a package that declares a field cannot hide that the host
    # stopped reading it.
    yield ('manifest fields the host reads (runtime 7)', lambda: contract_host_fields(runtime),
           lambda: code_manifest_fields(root), 'host/src/manifest.rs')
    yield ('manifest fields it passes on (runtime 7, pkboardgame 2, social 1 and 6)',
           lambda: contract_manifest_fields(runtime, games, social) - code_manifest_fields(root),
           lambda: shipped_manifest_fields(root) - code_manifest_fields(root), 'any package manifest')


def main():
    parser = argparse.ArgumentParser(description='Compare docs/contracts/ with the code.')
    parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument('-v', action='store_true', help='print the names too')
    args = parser.parse_args()
    total = failed = 0
    for title, contract, code, where in checks(args.root):
        try:
            wanted, found = contract(), code()
            if not wanted or not found:
                raise Unreadable('found no names in the ' + ('code' if wanted else 'contract'))
            problems = [f'{n}: in {where}, not in the contract' for n in sorted(found - wanted)]
            problems += [f'{n}: in the contract, not in {where}' for n in sorted(wanted - found)]
        except (Unreadable, OSError) as e:
            problems = [f'cannot compare: {e}']
        total += 1
        failed += bool(problems)
        print(f'FAIL  {title}' if problems else f'ok    {title}: {len(found)}')
        for p in problems:
            print(f'      {p}')
        if args.v and not problems:
            print('      ' + ', '.join(sorted(found)))
    print(f'RESULT: FAIL ({failed} of {total} comparisons)' if failed else f'RESULT: PASS ({total} comparisons)')
    return 1 if failed else 0


if __name__ == '__main__':
    sys.exit(main())
