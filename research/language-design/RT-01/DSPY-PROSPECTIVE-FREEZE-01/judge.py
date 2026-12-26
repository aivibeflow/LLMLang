import ast, json, operator

def positive(item):
    return json.dumps({'revision':item['rev'],'body':item['expected']},separators=(',',':'))

def pairs(rows):
    if len(rows)!=len(dict(rows)): raise ValueError('duplicate')
    return dict(rows)

def value(node,x):
    if isinstance(node,ast.Name) and node.id=='x': return x
    if isinstance(node,ast.Constant) and type(node.value) is int and abs(node.value)<=100: return node.value
    if isinstance(node,ast.UnaryOp) and isinstance(node.op,ast.USub): return -value(node.operand,x)
    if isinstance(node,ast.BinOp) and type(node.op) in (ast.Add,ast.Sub,ast.Mult):
        f = {ast.Add:operator.add,ast.Sub:operator.sub,ast.Mult:operator.mul}[type(node.op)]
        return f(value(node.left,x),value(node.right,x))
    if isinstance(node,ast.Compare) and len(node.ops)==len(node.comparators)==1 and type(node.ops[0]) in (ast.Lt,ast.LtE):
        f = {ast.Lt:operator.lt,ast.LtE:operator.le}[type(node.ops[0])]
        return f(value(node.left,x),value(node.comparators[0],x))
    if isinstance(node,ast.IfExp): return value(node.body if value(node.test,x) else node.orelse,x)
    raise ValueError('outside arithmetic subset')

def expected(row,x):
    k=row['k']
    match row['observation']:
        case 'offset': return x+k
        case 'scale': return k*x
        case 'sign': return x-3 if x<0 else x+k
        case 'outer-shift': return k*(x+5)
        case 'inner-shift': return 4*(x+k)
        case 'guard': return x-1 if x<=k else 3*x
        case 'right-factor': return (x+2)*(x-k)
        case 'nested-window': return x if x>=4 else (x-5 if x<0 else x+k)
        case 'negative-product': return 0-(x+1)*k
        case 'squared-else': return 2*x if x<-2 else x*x-k
        case 'piecewise-scale': return (x+2) if x<0 else k*x
    raise ValueError(row['observation'])

def grade(raw,item):
    try:
        obj=json.loads(raw,object_pairs_hook=pairs)
        if type(obj) is not dict or set(obj)!={'revision','body'} or any(type(v) is not str for v in obj.values()): return 'shape'
    except (ValueError,UnicodeError,RecursionError): return 'shape'
    if obj['revision']!=item['rev']: return 'stale'
    target=ast.parse(item['expected'], mode='eval').body
    domain=tuple(range(-16,17))
    assert tuple(value(target,x) for x in domain) == tuple(expected(item,x) for x in domain)
    try:
        root=ast.parse(obj['body'], mode='eval').body
        vals=tuple(value(root,x) for x in domain)
    except (ValueError,SyntaxError,RecursionError): return 'unsupported'
    if vals != tuple(expected(item,x) for x in domain): return 'value'
    return 'accepted' if ast.dump(root)==ast.dump(target) else 'scope'
