export function audit(english, russian, oldEnglish, oldRussian, citations, omitted, jobs) {
  function insist(ok,msg){if(!ok)throw Error(msg);}
  function read(s){const l=s.split("\n"),h=[];
    for(let i=0;i<l.length;i++){const m=l[i].match(/^#{1,5}\s+(?:(Stage|Этап)\s+)?([0-9]+[A-Z]?(?:\.[0-9]+[A-Z]?)*)(?:[.\s])/);
      if(m)h.push([(m[1]?"stage:":"")+m[2],i]);}
    insist(new Set(h.map(([k])=>k)).size===h.length,"duplicate heading");
    return new Map(h.map(([id,i],k)=>[id,{line:i+1,end:h[k+1]?.[1]??l.length,body:l.slice(i+1,h[k+1]?.[1]).join("\n").trim()}]));
  }
  const en=read(english),ru=read(russian),oe=read(oldEnglish),or=read(oldRussian);
  const common=[...en.keys()].filter(k=>ru.has(k));
  const englishOnly=[...en.keys()].filter(k=>!ru.has(k)), russianOnly=[...ru.keys()].filter(k=>!en.has(k));
  insist(common.length===85&&englishOnly.join(",")==="18A.9"&&!russianOnly.length,"heading inventory mismatch");
  const changed=(x,y)=>[...x.keys()].filter(k=>x.get(k).body!==y.get(k)?.body);
  const coord=(x,k)=>x.has(k)?[x.get(k).line,x.get(k).end]:null;
  const sectionCoords=Object.fromEntries(["3.4","5.1","15.1","15.2","18A.1","18A.4","18A.9"].map(k=>[k,{english:coord(en,k),russian:coord(ru,k)}]));
  insist(en.get("3.4").body===ru.get("3.4").body,"same-language section changed");
  const nonArrival=Object.entries(citations.current_url_dispositions).filter(([k])=>k!=="reachable").reduce((n,[,v])=>n+v,0);
  insist(nonArrival===726&&citations.current_urls===1316&&nonArrival+citations.current_url_dispositions.reachable===1316,"bad disposition coverage");
  const paths=new Set(omitted.occurrences.map(x=>JSON.stringify([x.upstream_revision,x.upstream_target.sha])));
  const families={};for(const x of omitted.occurrences)families[x.family]=(families[x.family]||0)+1;
  insist(omitted.occurrences.length===38&&paths.size===13&&Object.values(families).sort((a,b)=>a-b).join(",")==="6,32","bad upstream scope");
  insist(jobs.length===2&&new Set(jobs.map(x=>x.job)).size===2,"bad job roster");
  for(const j of jobs){const lines=j.selected.map(([,l])=>l),found=p=>lines.some(x=>p.test(x));
    insist(lines.some(l=>l.endsWith(" "+j.sha))&&found(/Lean \(version 4\.34\.0/)&&found(/lake env lean --run Main\.lean/)
      &&lines.some(l=>l.includes("canonical version-"+j.schema+" JSON query"))
      &&found(/Lean decoder .*adversarial tests passed/)&&found(/reject old schema \/1/)===(j.schema===2),"job contents disagree");}
  return {common_headings:common.length,englishOnly,russianOnly,changed_bodies:{en:changed(en,oe),ru:changed(ru,or)},sectionCoords,nonArrival,upstream_omitted:omitted.occurrences.length,distinct_upstream_blobs:paths.size,omissions_by_family:families,checked_jobs:jobs.map(x=>x.job)};
}
import {execFileSync} from "node:child_process";
import {readFileSync} from "node:fs";
const read=(rev,p)=>execFileSync("git",["show",rev+":"+p],{encoding:"utf8"});
const cur="153976c60f209f761da543f3a8b7e3e3760287f9", old="9176a0144c43833b77511af6c1c71bdcea6d6797";
const [e,r]=["research/language-design/RT-01/LLMLang-CONCEPT.md","research/language-design/RT-01/LLMLang-CONCEPT.ru.md"];
const s=JSON.parse(read(cur,"research/research-management/RT-00/CORPUS-C5-LEDGER-01/citations-summary.json"));
const o=JSON.parse(read(cur,"research/research-management/RT-00/OMITTED-SNAPSHOT-TARGETS-01/evidence.json"));
const j=JSON.parse(readFileSync(new URL("./lean-excerpts.json",import.meta.url),"utf8"));
console.log(JSON.stringify(audit(read(cur,e),read(cur,r),read(old,e),read(old,r),s,o,j),null,2));
