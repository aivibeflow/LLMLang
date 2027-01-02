"""Replay frozen Bochs observations and check extracted propositions in Lean."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SHA = lambda data: hashlib.sha256(data).hexdigest()
PROTOCOL = HERE / 'protocol.json'
assert SHA(PROTOCOL.read_bytes()) == '600421dd78da785590938222bb9969cc1ba6c7980aa131560efb8afdd4e2a12e'
P = json.loads(PROTOCOL.read_bytes())
CHECKS = []
ROOT = 0xf001001
KERNEL = 0xffffffff80000000


def proof(proposition):
    CHECKS.append(f'example : {proposition} := by decide +kernel')


def reg(lines, name):
    values = [m[1] for line in lines if
              (m := re.match(rf'^{name}\s*[:=]\s*(?:0x)?([0-9a-f_]+)\b', line))]
    assert len(values) == 1, name
    return int(values[0], 16)


def regs(lines, full=True):
    names = 'rip rsp cs ss eflags' + (' rcx r11' if full else '')
    return [reg(lines, k) for k in names.split()]


def opcode(lines, expected):
    (pa, cs, ip, code), = [m.groups() for line in lines if
        (m := re.match(r'^\(0\) \[(0x\w+)\] (\w+):(\w+) .*; ([0-9a-f]+)$', line))]
    assert int(ip, 16) == reg(lines, 'rip') and int(cs, 16) == reg(lines, 'cs')
    offset = KERNEL if int(cs, 16) == 8 else 0x400000 - 0xa21000
    assert int(pa, 16) + offset == int(ip, 16) and code == expected


def sections(lines):
    out = []
    for line in lines:
        if line.startswith('Next at t='):
            out.append([])
        elif out:
            out[-1].append(line)
    return out


def read(lines, addr, size=8):
    memory = {}
    for line in lines:
        if '<bogus+' in line:
            start = int(line.split()[0], 16)
            for word in line.split(':')[1].split():
                assert start not in memory
                memory[start] = int(word, 16).to_bytes(4, 'little')
                start += 4
    return int.from_bytes(b''.join(memory[i] for i in range(addr, addr+size, 4)), 'little')


def literal(r):
    return '⟨' + ','.join(map(str, r)) + '⟩'


def calls(rows, other):
    result = {}
    for name, real in [('yield', True), ('no-syscall', False)]:
        r = rows[name]['register_lines']
        assert rows[name]['breakpoint_order'] == ([1,2,3,4,5,6] if real else [1,2,3,4,6])
        msrs = []
        for key, index in [('STAR', 1), ('LSTAR', 2), ('FMASK', 4)]:
            a, b = r[key+'_before'], r[key+'_after']
            opcode(a, '0f30')
            assert reg(a, 'cs') == 8 and reg(a, 'rcx') == 0xc0000080 + index
            assert reg(b, 'rip') == reg(a, 'rip') + 2
            msrs.append(((reg(a, 'rdx') << 32) + (reg(a, 'rax') % 2**32)) % 2**64)
        star, target, mask = msrs
        assert msrs == [0x2b000800000000, 0xffffffff80807778, 0x257fd5]
        u, e, z = [r[k] for k in ('user_before','entry_or_noop','user_restored')]
        m = r['user_after'] if real else e
        branch = other[name]
        for key, lines in [('1',u), ('3',m), ('4',z)]:
            assert regs(lines) == regs(branch[key])
            assert reg(lines,'CR3') == ROOT and reg(lines,'EFER') == 0x501
        bx = reg(branch['3'],'rbx')
        assert all(reg(x,'EFER') == 0x501 for x in r.values())
        assert bx == reg(u,'rsp') == 0x400ff0 and reg(u,'rdx') == 2**64-7
        assert regs(u) == [0x40001b,bx,43,51,514,0,0]
        opcode(u, '0f05' if real else '6690')
        opcode(m, '4889dc')
        opcode(z, 'f390')
        args = f'{star} {target} {mask}'
        def step(code, before, after):
            proof(f'step 0x{code} {args} 0x501 {bx} {literal(regs(before))} = .next {literal(regs(after))}')
        if real:
            t = r['sysret']
            opcode(t,'480f07')
            assert reg(t,'rip') == 0xffffffff80807c36
            assert regs(e) == [target,bx,8,16,2,0x40001d,514]
            assert regs(t)[1:3] == [0,8] and regs(t)[5:] == regs(e)[5:]
            assert regs(m) == [0x40001d,0,59,51,514,0x40001d,514]
            step('0f05',u,e)
            step('480f07',t,m)
            proof(f'step 0x0f05 {args} 0x500 {bx} {literal(regs(u))} = .ud')
            proof(f'step 0x480f07 {args} 0x501 {bx} {literal(regs(u))} = .gp')
            bad = regs(t)
            bad[5] = 2**47
            proof(f'step 0x480f07 {args} 0x501 {bx} {literal(bad)} = .gp')
        else:
            assert regs(e) == [0x40001d] + regs(u)[1:]
            step('6690',u,e)
        assert regs(z) == [0x400020,bx] + regs(m)[2:]
        step('4889dc',m,z)
        result[name] = dict(msrs=msrs, before=regs(u), entry=regs(e), mov=regs(m), resumed=regs(z))
    return result


def timer(tss, trace):
    loc = tss['linked']
    _, loaded, first, _, irq = sections(tss['trace'])
    u, control, entry, _, _, _, ret, out = sections(trace)
    top = read(loaded, loc['tss'] + 36)
    base, size = loc['irq_stack'], loc['irq_stack_bytes']
    assert top == base + 48 and size == 64
    gate = read(u, loc['idt'] + 157*16, 16)
    assert gate == read(first, loc['timer_gate'], 16)
    stub = loc['timer_stub']
    assert gate == ((stub >> 16) << 48) + 0x8e0100080000 + (stub & 65535)
    user, early, exit_state = [regs(a, False) for a in (u,entry,out)]
    assert regs(control, False) == user == [0x40000a,0,43,51,514]
    assert early == regs(irq, False) == [stub+2,base,8,0,2]
    assert all(reg(a, 'CR3') == ROOT for a in (u,control,entry,ret,out))
    opcode(entry,'48f744241003000000')
    opcode(ret,'48cf')
    opcode(out,'ebfc')
    frame = [read(entry, base+8*i) for i in range(6)]
    assert frame == [0,0x40000c,43,514,0,51]
    assert reg(ret,'rsp') == base+8 and reg(ret,'cs') == 8
    popped = [read(ret, reg(ret,'rsp')+8*i) for i in range(5)]
    assert popped == frame[1:] and exit_state == [frame[1]] + user[1:]
    # Interrupt phase is an input, constrained by both instruction boundaries.
    args = f'{base} {size} {frame[1]} {user}'
    proof(f'deliver {gate} {top} {args} = some ({early}, {frame})')
    proof(f'deliver {gate ^ (1<<32)} {top} {args} = none')
    proof(f'deliver {gate} {top-16} {args} = none')
    proof(f'iret 0x48cf 8 {popped} = some {exit_state}')
    proof(f'iret 0x48cf 8 {[2**47]+popped[1:]} = none')
    return dict(gate=hex(gate), ist=top, entry=early, frame=frame, resumed=exit_state)


def mapping(lines, pat):
    cr0, cr3, cr4, efer = [reg(lines,k) for k in ('CR0','CR3','CR4','EFER')]
    assert (cr0,cr3,cr4,efer) == (0xe0010033,ROOT,0x170220,0x501)
    opcode(lines,'f390')
    assert reg(lines,'rip') == 0x40000a
    # Independent fixed physical locations, compared with Lean's computed indices.
    reads = [(a,read(lines,a)) for a in (0xf001000,0xf005000,0xf006010,0xf007000)]
    null = reads[:2] + [(0xf006000,read(lines,0xf006000))]
    words = [e for a,e in reads]
    assert words == [0xf005027,0xf006027,0xf007027,0xa21027] and null[-1][1] == 0
    code = read(lines,0xa21000,16).to_bytes(16,'little')
    assert code[:14].hex() == '49bf393943504c4d4c4cf390ebfc'
    payload = list(code[:14])
    marker = reg(lines, "r15")
    assert marker == 0x4c4c4d4c50433939
    proof(f"idleStep {payload} (0,0) = some (10,{marker})")
    proof(f"idleStep {payload} (10,{marker}) = some (12,{marker})")
    proof(f"idleStep {payload} (12,{marker}) = some (10,{marker})")
    CHECKS.append(f"example (n : Nat) : ∃ s, runLoop {payload} (10,{marker}) n = some s ∧ loopAt {marker} s := "
                  f"loopClosed _ _ (by decide +kernel) (by decide +kernel) n")
    proof(f'walk {cr3} 0x40000a {reads} = some 0xa2100a')
    proof(f'walk {cr3} 0 {null} = none')
    proof(f'walk {cr3+4096} 0x40000a {reads} = none')
    trace = pat['observations']['baseline']['trace']
    old, written, user = [int(l.split()[-1],16) for l in trace if l.startswith('pat =')]
    assert written == user == (old & 0xfffffff8f8f8f8f8) | 0x100070406
    slots = list(user.to_bytes(8,'little'))
    assert slots == [6,4,7,0,1,4,7,0]
    for i, value in enumerate(slots):
        pte = words[-1] + (i%4)*8 + (i//4)*128
        proof(f'slot {user} {pte} = {value}')
    checks = {}
    def test(label, expected, entries=words, mode='ux', wp=cr0, features=cr4, ext=efer, flags=514):
        args = ' '.join(str(c in mode).lower() for c in 'uwx')
        proof(f'access {entries} {wp} {features} {ext} {flags} {args} = .{expected}')
        checks[label] = expected
    test('user-fetch','ok')
    test('null-read','absent',[e for a,e in null],'u')
    for level in range(4):
        for bit, mode, outcome in [(0,'ux','absent'),(1,'uw','protection'),
                                    (2,'u','protection'),(63,'ux','reserved')]:
            changed = words.copy()
            changed[level] ^= 1 << bit
            test(f'level-{4-level}-flip-{bit}',outcome,changed,mode)
        test(f'level-{4-level}-nxe','protection',changed,ext=efer | 2048)
    ro = [words[0]-2] + words[1:]
    test('wp','protection',ro,'w')
    test('no-wp','ok',ro,'w',wp=cr0-65536)
    test('smep','protection',mode='x')
    test('no-smep','ok',mode='x',features=cr4-2**20)
    test('smap','protection',mode='r',features=cr4+2**21)
    test('ac','ok',mode='r',features=cr4+2**21,flags=514+2**18)
    test('large','outside',[words[0],words[1]+128]+words[2:])
    return dict(cr3=cr3, cr0=cr0, cr4=cr4, efer=efer, reads=reads, null=null,
                probe=code[:14].hex(), pat=slots, access=checks)


def invalidation(rows):
    a, b = rows['before'], rows['after']
    opcode(a,'660f38821424')
    assert reg(a,'CR4') & 2**17 and reg(a,'cs') == 8
    pc = reg(a,'rip')
    assert reg(a,'rdx') == reg(b,'rdx') == 2
    assert reg(a,'rsp') == reg(b,'rsp') and read(a,reg(a,'rsp'),16) == 0
    assert reg(b,'rip') == pc+6 == 0xffffffff8010c4d9
    assert reg(rows['user'],'CR3') == ROOT
    sample = '[(1,false,4096),(2,false,8192),(0,true,12288)]'
    proof(f'inv 0x660f38821424 8 2 0 {pc} true {sample} = some ({pc+6}, [])')
    proof(f'inv 0x660f38821424 8 3 0 {pc} true {sample} = none')
    return dict(issue=pc, successor=pc+6, actual_effect='unobserved')


def validate(records):
    assert [(k,SHA(v)) for k,v in records] == list(P['inputs'].items())


def rejects(fn, *args):
    try:
        fn(*args)
    except AssertionError:
        return
    raise ValueError('accepted negative control')


def main():
    if not __debug__:
        raise RuntimeError('assertions required')
    lean = sys.argv[1]
    version = subprocess.check_output([lean,'--version'],text=True).strip()
    assert 'version 4.36.0,' in version
    records = [(k,(HERE.parent/k).read_bytes()) for k in P['inputs']]
    validate(records)
    raw = [(k,v) for k,v in records if k.endswith('raw-observation.json')]
    a, b = raw[:2]
    for replacement in [[],[a,a],[(a[0],a[1]+b' ')],[(a[0],b[1])]]:
        i = records.index(a)
        rejects(validate, records[:i]+replacement+records[i+1:])
    results = {}
    for name, digest in P['profiles'].items():
        def get(study):
            (path,data), = [(k,v) for k,v in raw if k.startswith(study)]
            doc = json.loads(data)
            for key in ('profiles','runs','seed_37'):
                if key in doc:
                    doc = doc[key]
            obs = doc[name]
            evidence = json.loads(dict(records)[path.replace('raw-observation','evidence')])
            if 'media' in obs:
                assert obs['media']['kernel_sha256'] == digest
            else:
                rows = evidence.get('profiles',evidence.get('results'))
                assert digest in json.dumps(rows[name])
            return obs
        start = len(CHECKS)
        timer_rows = get('SEL4-X64-PC99-TIMER')
        tss = get('PC99-TSS')
        call_rows = get('PC99-SYSCALL')
        other = get('SEL4-X64-BOCHS-YIELD')
        result = dict(calls=calls(call_rows,other), timer=timer(tss,timer_rows),
                      mapping=mapping(get('SEL4-X64-PC99-PAGE'),get('PC99-PAT')),
                      invpcid=invalidation(get('SEL4-X64-PC99-INV')))
        result['examples'] = len(CHECKS)-start
        results[name] = result
        # Exercise the semantic comparisons after the digest gate.
        for old,new in [('0x00085347','0x00085346'),('0x0040000c','0x0040000d'),
                        ('; 48cf','; 48ce')]:
            rejects(timer,tss,[line.replace(old,new) for line in timer_rows])
        stale = get('PC99-TSS')
        stale['linked']['irq_stack'] += 16
        rejects(timer,stale,timer_rows)
        bad = call_rows['yield']['register_lines']['sysret']
        bad.append('rsp: 0')
        rejects(calls,call_rows,other)
        del CHECKS[start+result['examples']:]
    model = (HERE/'Boundaries.lean').read_bytes()
    fixtures = '\n'.join(CHECKS).encode()
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)/'Trial.lean'
        path.write_bytes(model+b'\n'+fixtures+b'\n')
        subprocess.run([lean,'-DwarningAsError=true',str(path)], check=True, timeout=110)
    report = dict(results=results, protocol=SHA(PROTOCOL.read_bytes()),
                          model=SHA(model), fixtures=SHA(fixtures), lean=version,
                          checker=SHA(Path(__file__).read_bytes()), python=sys.version.split()[0],
                          input_controls=['missing','duplicate','stale','swapped'],
                          semantic_controls=['gate','saved PC','iret bytes','stack','duplicate RSP'],
                          verdict_control='changed actual effect')
    def compare(candidate):
        assert json.dumps(candidate,sort_keys=True) == json.dumps(report,sort_keys=True)
    altered = deepcopy(report)
    altered['results']['upstream-default']['invpcid']['actual_effect'] = 'verified'
    rejects(compare,altered)
    if len(sys.argv) == 3:
        compare(json.loads(Path(sys.argv[2]).read_bytes()))
    print(json.dumps(report, indent=2,sort_keys=True))


if __name__ == '__main__':
    main()
