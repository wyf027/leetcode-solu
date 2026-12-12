'use strict';
const $=id=>document.getElementById(id), rows=window.LIBRARY, hub='https://github.com/wyf027/';
const search=$('q'),platform=$('platform'),topic=$('topic'),size=20;
const fmt=n=>n.toLocaleString('en-US');
const notes=r=>r.notes.filter(n=>!n[3]);
const filters={'全部':()=>true,'有笔记':r=>notes(r).length,'多解法':r=>notes(r).length>1,'有演示':r=>r.demo,'有视频':r=>r.videos.length,'错题':r=>r.tags.includes('错题')||r.platform==='复习','项目':r=>r.repo};
let filter='全部',page=1;
const keys=rows.map(r=>[r.platform,r.code,r.title,...r.tags,...r.notes.flat(),r.demo,...r.videos].join(' ').toLowerCase());
function add(el,tag,text){const c=document.createElement(tag);c.textContent=text;el.append(c);return c}
function link(el,title,url,type){const a=add(el,'a',title);a.href=url;a.target='_blank';a.rel='noopener noreferrer';a.dataset.type=type;return a}
function options(el,vals){for(const v of new Set(vals))el.add(new Option(v,v))}
options(platform,rows.map(r=>r.platform));
options(topic,rows.flatMap(r=>r.platform==='LeetCode'?r.tags:[]).filter(x=>x!=='日常练习'&&!x.startsWith('special')).sort((a,b)=>a.localeCompare(b,'zh-CN')));
$('summary').textContent=[fmt(rows.filter(r=>r.demo).length)+' 个交互页',fmt(rows.reduce((a,r)=>a+r.videos.length,0))+' 个视频',rows.filter(r=>r.repo).length+' 个项目'].join('　/　');
for(const label of Object.keys(filters))add($('tabs'),'button',label).onclick=()=>{filter=label;platform.value=topic.value='';render()};
const params=new URLSearchParams(location.search);
search.value=params.get('q')||'';
function render(p=1){
 const q=search.value.trim().toLowerCase(), numeric=/^\d+$/.test(q);
 const hits=rows.filter((r,i)=>filters[filter](r)&&(!platform.value||platform.value===r.platform)&&(!topic.value||r.tags.includes(topic.value))&&
   (numeric&&r.platform==='LeetCode'&&/^\d+$/.test(r.code)?Number(q)===Number(r.code):q.split(/\s+/).every(w=>keys[i].includes(w))));
 if(numeric)hits.sort((a,b)=>Number(b.code==Number(q))-Number(a.code==Number(q)));
 const pages=Math.max(1,Math.ceil(hits.length/size));page=Math.max(1,Math.min(p,pages));
 for(const b of $('tabs').children)b.setAttribute('aria-pressed',String(b.textContent===filter));
 const list=$('items');list.replaceChildren();
 $('count').replaceChildren();add($('count'),'b',fmt(hits.length));$('count').append(' 条结果');
 if(!hits.length)add(list,'p','没有找到匹配的资料。试试重置筛选或换个关键词。');
 for(const r of hits.slice((page-1)*size,page*size)){
  const line=add(list,'article',''),lc=r.platform==='LeetCode'&&!r.code.includes('/');
  add(line,'code',lc?'# '+r.code.replace('interview-','面试 '):r.platform);
  const body=add(line,'div','');add(body,'strong',r.title);
  const meta=lc?r.demo.split('-').slice(1).join(' '):r.repo||r.notes[0]?.[1].split('/').slice(0,-1).join(' / ');
  if(meta)add(body,'small',meta);
  const links=add(line,'div','');links.className='resources';
  for(const [tag,path,original,empty] of r.notes){
   const title=empty?'待补':tag;
   link(links,title+' · '+path.split('.').pop(),hub+'leetcode-solu/blob/main/'+encodeURI(path).replaceAll('#','%23').replaceAll('?','%3F'),'note').title=original;
  }
  if(r.demo)link(links,'演示源码 ↗',hub+'algorithm-visualization/blob/main/project/leetcode-interactive/'+encodeURIComponent(r.demo)+'.html','demo');
  for(const v of r.videos)link(links,r.videos.length>1?(v.startsWith('output')?'视频 A':'视频 B'):'视频 ↗',hub+'leetcode-solu/blob/media/'+encodeURI(v),'video');
  if(r.repo)link(links,'进入项目 ↗',hub+r.repo+'/tree/main/project/'+encodeURIComponent(r.title),'repo');
 }
 $('page').textContent=page+' / '+pages;$('prev').disabled=page===1;$('next').disabled=page===pages;
}
search.oninput=platform.onchange=topic.onchange=()=>render();
document.querySelector('form').onsubmit=e=>{e.preventDefault();render()};
$('reset').onclick=()=>{search.value=platform.value=topic.value='';filter='全部';render();search.focus()};
for(const [id,delta] of [['prev',-1],['next',1]])$(id).onclick=()=>{render(page+delta);$('tabs').scrollIntoView()};
render();
