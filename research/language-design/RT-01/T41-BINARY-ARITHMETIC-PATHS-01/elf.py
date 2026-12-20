"""Read the exact little-endian Linux x86-64 ET_DYN symbol extents."""

import struct


def section_header(data, offset, i):
    return struct.unpack_from("<IIQQQQIIQQ", data, offset + 64 * i)


def target_entries(data, names):
    (
        ident, kind, architecture, version, _, phoff, shoff, _, header_size,
        phsize, phnum, shsize, shnum, _,
    ) = struct.unpack_from("<16sHHIQQQIHHHHHH", data)
    assert ident[:9] == b"\x7fELF\x02\x01\x01\x00\x00" and (kind, architecture, version) == (3, 62, 1)
    assert (header_size, phsize, shsize) == (64, 56, 64)
    assert phoff + phsize * phnum <= len(data) and shoff + shsize * shnum <= len(data)
    segments = []
    for i in range(phnum):
        p_type, flags, offset, address, _, file_size, _, align = struct.unpack_from("<IIQQQQQQ", data, phoff + phsize*i)
        if p_type == 1 and flags & 1:
            assert offset + file_size <= len(data) and offset % align == address % align
            segments.append((address, offset, file_size, flags, align))
    headers = [section_header(data, shoff, i) for i in range(shnum)]
    symbols = {}
    relocation_spots = []
    for _, typ, _, _, off, size, link, _, _, width in headers:
        if typ in (4, 9):  # RELA and REL relocation tables
            assert width == (24 if typ == 4 else 16) and size % width == 0
            relocation_spots.extend(struct.unpack_from("<Q", data, pos)[0] for pos in range(off, off+size, width))
        elif typ == 19:  # RELR is outside the selected fixture.
            raise AssertionError("unexpected packed relocation table")
        elif typ == 11:  # dynamic symbols
            assert width == 24 and size % width == 0
            _, strings_type, _, _, strings_off, strings_size, *_ = headers[link]
            assert strings_type == 3
            strings = data[strings_off:strings_off+strings_size]
            for pos in range(off, off+size, width):
                start, info, other, section, address, length = struct.unpack_from("<IBBHQQ", data, pos)
                end = strings.index(0, start)
                name = strings[start:end].decode()
                if name not in names:
                    continue
                assert name not in symbols and length > 0 and info & 15 == 2 and section and other & 3 == 0
                symbols[name] = (address, length)
    assert set(symbols) == set(names)
    entries = {}
    for name, (start, length) in symbols.items():
        containing = [seg for seg in segments if seg[0] <= start and start + length <= seg[0] + seg[2]]
        (address, offset, _, flags, align), = containing
        assert all(not start - 7 <= relocation < start + length for relocation in relocation_spots)
        at = offset + start - address
        entry = data[at:at+length]
        entries[name] = {"virtual_address": start, "file_offset": at, "extent": length,
                         "load_flags": flags, "load_alignment": align, "data": entry}
    return entries
