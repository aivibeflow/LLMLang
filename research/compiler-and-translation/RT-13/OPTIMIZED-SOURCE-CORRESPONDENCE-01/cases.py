"""Fixed inputs and independent mathematical oracle."""
from itertools import product

LOW=-(1<<63)
HIGH=(1<<63)-1
NUMBERS=[LOW,LOW+1,LOW+2,-257,-16,-2,-1,0,1,2,15,16,256,HIGH-1,HIGH]
DIVISORS=[LOW,-3,-1,0,1,3,HIGH]
SCALAR="ordered_checks"
RECORD="ordered_digits"
VALUE="let previous = n - 1;"
DIVIDE="let ratio = 0 / divisor;"
SELECT="if n < 0 { return previous; } return ratio;"
BODY={
    "first":f"{{ {VALUE} {DIVIDE} {SELECT} }}",
    "reverse":f"{{ {DIVIDE} {VALUE} {SELECT} }}",
    "lazy":f"{{ {VALUE} if n < 0 {{ return previous; }} {DIVIDE} return ratio; }}",
    "changed":f"{{ {VALUE} {DIVIDE} if n < 0 {{ return n; }} return ratio; }}",
}
HI="x / 16u8"
LO="x - (x / 16u8) * 16u8"
FIELDS={"digits":[("upper",HI),("lower",LO)],"reorder":[("lower",LO),("upper",HI)],"swapped":[("upper",LO),("lower",HI)]}
INPUTS={SCALAR:list(product(NUMBERS,DIVISORS)),RECORD:[(i,) for i in range(256)]}
def oracle(case,n,d=None):
    if d is None:
        q,r=divmod(n,16)
        return [r,q] if case=="swapped" else [q,r]
    if case=="reverse" and d==0:return "DivisionByZero"
    if n==LOW:return "ArithmeticOverflow"
    if d==0 and (case!="lazy" or n>=0):return "DivisionByZero"
    return (n if case=="changed" else n-1) if n<0 else 0

def rules(case):
    if case in FIELDS:
        hi="x / 16"
        lo="x - (x / 16) * 16"
        if case=="swapped":hi,lo=lo,hi
        return [dict(kind="ensures",predicate=f"record_result(upper = {hi}, lower = {lo})")]
    val="n" if case=="changed" else "n - 1"
    success=f"(n < 0 and result == {val}) or (n >= 0 and result == 0)"
    overflow=f"n == {LOW}"+(" and divisor != 0" if case=="reverse" else "")
    zero="divisor == 0"+("" if case=="reverse" else " and n >= 0" if case=="lazy" else f" and n != {LOW}")
    result=[dict(kind="ensures",predicate=success)]
    for name,pred in [("ArithmeticOverflow",overflow),("DivisionByZero",zero)]:
        result.extend([dict(kind="error_declaration",error_label=name),dict(kind="error_guard",error_label=name,predicate=pred)])
    return result

def operations(package,negative=None):
    def ref(name):return {"local":name}
    ops=[dict(op="set_version",version="1",expected_version=None)]
    record=package==RECORD
    if record:
        ops.extend([dict(op="put_structure",id="pair",name=package+".Pair",parents=[],copy_policy="copyable",
            fields=[dict(name=n,type="U8") for n in ("upper","lower")]),
            dict(op="bind_structure",name=package+".Pair",structure=ref("pair"),expected_structure=None)])
    for name in ([negative] if negative else (FIELDS if record else BODY)):
        contract=name+"_goal"
        api=name+"_api"
        if record:
            fields=", ".join(k+": "+v for k,v in FIELDS[name])
            body="{ record::"+package+"::Pair { "+fields+" } }"
            sig=f"(x: U8) -> Structure<{package}.Pair>"
        else:
            body=BODY[name]
            sig="(n: I64, divisor: I64) -> I64"
        ops.extend([dict(op="put_contract",id=contract,rules=rules(("digits" if record else "first") if negative else name)),
            dict(op="put_function",id=name,signature=sig,canonical_body=body,provided_contract=ref(contract)),
            dict(op="put_interface",id=api,name=package+"."+name,public_contract=ref(contract)),
            dict(op="bind",interface=ref(api),implementation=ref(name),expected_implementation=None)])
        if record:ops.append(dict(op="put_export",interface=ref(api),declaration=dict(abi="linux-x86_64-sysv",symbol="llmlang_c_"+name)))
    return ops
