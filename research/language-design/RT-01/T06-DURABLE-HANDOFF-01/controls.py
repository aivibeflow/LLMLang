"""Reject corrupt development evidence without calling the server."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from assess import check


def controls(source):
    check(source, False)
    rows = [json.loads(line) for line in source.read_text().splitlines()]
    with TemporaryDirectory() as temp:
        test = Path(temp)/'events.jsonl'

        def reject(lines):
            test.write_text(''.join(json.dumps(row)+'\n' for row in lines))
            try:
                check(test, False)
            except (AssertionError, StopIteration):
                return
            raise RuntimeError('accepted damaged trace')

        reject(rows[:-1])
        reject(rows + rows[-1:])
        restart = next(row for row in rows if row.get('phase') == 'restart')
        pid = restart['pid']
        restart['pid'] = rows[1]['pid']
        reject(rows)
        restart['pid'] = pid
        result = rows[-1]['reply']['structuredContent']
        result['report']['report']['calls'][0]['callee_impl_hash'] = '0'*64
        reject(rows)


if __name__ == '__main__':
    controls(Path(sys.argv[1])/'events.jsonl')
