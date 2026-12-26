export function replay(receipt) {
  const categories = Object.entries(receipt.cases);
  const withheld=categories.filter(([_,row])=>!row.native);
  if (withheld.length!==1||withheld[0][0]!=="zero_wrong_goal"||withheld[0][1].status!=="REJECTED"||withheld[0][1].publication!=="VerificationFailed") throw new Error("wrong publication boundary");
  let count=0;
  for (const [name,row] of categories.filter(([_,r])=>r.native)) {
    const [o0,o3]=[row.native["0"],row.native["3"]];
    if (!o0||!o3||JSON.stringify(o0)!==JSON.stringify(o3)||Object.keys(row.native).length!==2||row.status!=="VERIFIED") throw new Error("mismatched optimization contexts");
    if ((o0.input_digest===o0.output_digest)===(name==="zero_exact_flip")) throw new Error("wrong bit observation direction");
    count+=o0.cases+o3.cases;
  }
  if(count!==49198||categories.length!==6)throw new Error("wrong test denominator");
  return {native_cases:count,positive_case_families:5,refused_publication_without_native_execution:withheld[0][0]};
}
import {execFileSync} from "node:child_process";
const value=JSON.parse(execFileSync("git",["show","153976c60f209f761da543f3a8b7e3e3760287f9:research/formal-verification/RT-33/F64-NATIVE-BRIDGE-01/evidence.json"],{encoding:"utf8"}));
console.log(JSON.stringify(replay(value),null,2));
