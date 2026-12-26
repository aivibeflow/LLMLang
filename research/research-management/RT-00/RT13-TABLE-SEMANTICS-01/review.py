"""Join the independently checked values to the four pinned numerical reports."""
from decimal import Decimal
import json
import re
from subprocess import check_output
import sys
from design import ADAPTERS, BASE, PROFILES, ROOT, WORK
from check import unique, require


def reports():
    names = ['DISPATCH-TIMING-2026-11-25', 'JIT-FRESH-PROCESS-2026-11-25',
             'JIT-MATERIALIZATION-LATENCY-2026-11-24', 'SHARED-LLVM-MODES']
    for name in names:
        path = ROOT / ('RT-13-' + name + '.md')
        yield check_output(['git', 'show', BASE + ':' + str(path)], text=True)


def numbers(text):
    return re.findall(r'[\d,]+\.\d+', text)


def compare(values, printed, divisor, indices):
    require(len(printed) == len(indices), 'statistic count')
    result = []
    for i, given in zip(indices, printed):
        claim = Decimal(given.replace(',', ''))
        exact = Decimal(values[i]) / (10 * divisor)
        tolerance = Decimal(5).scaleb(claim.as_tuple().exponent-1)
        result.append([given, str(exact), abs(exact - claim) <= tolerance])
    return result


def reconcile(groups, texts):
    dispatch, fresh, modules, shared = texts
    output = {}
    def table(text, names, columns, indices):
        rows = [line for line in text.splitlines() if line.startswith('|') and numbers(line)]
        require(len(rows) == len(names), 'profile count')
        for row, (name, profile) in zip(rows, names, strict=True):
            label, *cells = [part.strip() for part in row.strip('|').split('|')]
            require(label == name, 'table role')
            for cell, (group, divisor) in zip(cells, columns, strict=True):
                output[group+'/'+profile] = compare(groups[group][0][profile], numbers(cell), divisor, indices)
    adapters = zip(['Direct C runtime', 'C adapter', 'C++ adapter', 'Rust adapter', 'Go cgo adapter'],
                   [ADAPTERS[i] for i in (0, 1, 2, 4, 3)])
    jit = list(zip(['LLVM ORC O0', 'LLVM ORC O3', 'Cranelift `none`', 'Cranelift `speed`'], PROFILES))
    table(dispatch, list(adapters), [(w, 524288) for w in WORK], [3, 1, 5])
    table(fresh, jit, [('fresh.process', 1000000), ('fresh.jit', 1000000), ('fresh.rss', 1024)], [3, 2, 4])
    table(modules, jit, [('builds-paused.first', 1000), ('builds-paused.later', 1000)], [3, 2, 4])
    sentence = shared.split('Median process durations are ')[1].split('. These apply')[0]
    for profile, number in zip(PROFILES, numbers(sentence), strict=True):
        output['shared.process/'+profile] = compare(groups['shared.process'][0][profile],
                                                   [number], 1000000, [3])
    require(len(output) == 34 and sum(map(len, output.values())) == 94, 'claim count')
    return output


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'registered':
        raise SystemExit('use registered FILE')
    with open(sys.argv[2]) as source:
        observations = json.load(source, object_pairs_hook=unique)
    print(json.dumps(reconcile(observations['groups'], reports()), indent=2))
