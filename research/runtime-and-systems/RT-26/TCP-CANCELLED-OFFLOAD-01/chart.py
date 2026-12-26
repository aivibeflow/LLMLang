"""Create the transport, copying and delivery comparison from the audited profiles."""
import argparse
from html import escape
import json
from pathlib import Path


MEASURES = [
    ("TCP socket payload", "scoped_tcp_payload_bytes", "#345a83"),
    ("Peer copied by peek", "peer_peek_copied_bytes", "#7d5e99"),
    ("Delegate copied and dequeued", "delegate_copied_and_dequeued_bytes", "#b05d24"),
    ("Delivered to awaiting task", "delegate_logical_delivered_bytes", "#287169"),
]


def svg(data):
    rows = data["profiles"]
    assert len(rows) == 4
    width, height = 760, 488
    x0, scale = 235, 57
    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img" aria-labelledby="title desc">',
        '<title id="title">Private TCP payload compared with peer copy, delegate dequeue and task delivery</title>',
        '<desc id="desc">Four modes: 2 or 7 payload bytes with and without task cancellation. Cancellation retains delegate copying but suppresses logical delivery. All values are scoped per case.</desc>',
        '<rect width="100%" height="100%" fill="#fff"/>',
        '<g font-family="sans-serif" fill="#202c37" font-size="14">',
        '<text x="24" y="28" font-size="19" font-weight="bold">One private TCP connection per process</text>',
    ]
    for index, (label, _, color) in enumerate(MEASURES):
        left = 24 + index % 2 * 350
        y = 50 + index // 2 * 24
        lines += [f'<rect x="{left}" y="{y - 10}" width="14" height="12" fill="{color}"/>',
                  f'<text x="{left + 20}" y="{y}">{escape(label)}</text>']
    for value in range(8):
        x = x0 + value * scale
        lines += [f'<line x1="{x}" y1="98" x2="{x}" y2="435" stroke="#d6dde3"/>',
                  f'<text x="{x}" y="455" text-anchor="middle">{value}</text>']
    for index, row in enumerate(rows):
        y = 108 + index * 82
        cancellation = "cancelled" if row["cancellation_acknowledged"] else "uncancelled"
        label = f'{row["scoped_tcp_payload_bytes"]} bytes, {cancellation}'
        lines.append(f'<text x="24" y="{y + 24}">{escape(label)}</text>')
        for offset, (_, field, color) in enumerate(MEASURES):
            y_bar = y + 16 * offset
            value = row[field]
            lines += [f'<rect x="{x0}" y="{y_bar}" width="{value * scale}" height="12" fill="{color}"/>',
                      f'<text x="{x0 + value * scale + 5}" y="{y_bar + 11}" font-size="11">{value}</text>']
    lines.append('<text x="435" y="476" text-anchor="middle">Bytes per scope and observation</text></g></svg>')
    return "\n".join(lines) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summary", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(svg(json.loads(args.summary.read_bytes())))
