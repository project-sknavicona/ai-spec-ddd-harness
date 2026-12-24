(()=>{const me=document.currentScript;const wrap=me&&me.previousElementSibling;if(!wrap)return;const inp=wrap.querySelector('.gsearch'),box=wrap.querySelector('.gres');if(!inp||!box)return;
const src=inp.dataset.idx;const root=src.replace(/search\.js$/,'');let loading=null,hits=[],sel=-1;
const norm=s=>(s||'').normalize('NFKC').toLowerCase();
const esc=s=>s.replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function load(){if(window.SDH_INDEX)return Promise.resolve();if(loading)return loading;loading=new Promise((ok,ng)=>{const s=document.createElement('script');s.src=src;s.onload=ok;s.onerror=()=>{loading=null;ng();};document.head.appendChild(s);});return loading;}
function mark(s,ts){let o=esc(s);ts.forEach(t=>{if(!t)return;const re=new RegExp(t.replace(/[.*+?^${}()|[\]\\]/g,'\\$&'),'gi');o=o.replace(re,m=>'<mark>'+m+'</mark>');});return o;}
function snip(x,ts){const n=norm(x);let at=-1;for(const t of ts){const k=n.indexOf(t);if(k>=0&&(at<0||k<at))at=k;}if(at<0)at=0;const a=Math.max(0,at-40);return (a>0?'…':'')+x.slice(a,a+140)+(a+140<x.length?'…':'');}
function run(){const q=inp.value.trim();const ts=norm(q).split(/\s+/).filter(Boolean);sel=-1;if(!ts.length){box.hidden=true;box.innerHTML='';return;}
 if(!window.SDH_INDEX){box.hidden=false;box.innerHTML='<div class="grn">索引を読んでいます…</div>';load().then(run,()=>{box.innerHTML='<div class="grn">索引（search.js）を読めませんでした</div>';});return;}
 const res=[];const pageHit=new Set();
 for(const e of window.SDH_INDEX){if(!e.n)e.n=norm(e.l+' '+e.x);if(!ts.every(t=>e.n.includes(t)))continue;let sc=0;const l=norm(e.l),i=norm(e.i);ts.forEach(t=>{if(i===t||l.startsWith(t))sc+=30;else if(i.includes(t))sc+=12;if(l.includes(t))sc+=6;});sc+=e.i?4:0;sc-=Math.min(3,e.x.length/1500);if(e.i)pageHit.add(e.u);res.push([sc,e]);}
 hits=res.filter(([,e])=>e.i||!pageHit.has(e.u)).sort((a,b)=>b[0]-a[0]).map(r=>r[1]);
 const shown=hits.slice(0,40);
 box.innerHTML=(shown.length?'':'<div class="grn">見つかりませんでした</div>')+shown.map((e,k)=>'<a class="gr" role="option" data-k="'+k+'" href="'+esc(root+e.u+(e.i&&!e.u.includes('#')?'#'+encodeURIComponent(e.i):''))+'"><span class="grp">'+esc(e.p)+'</span><span class="grl">'+mark(e.l,ts)+'</span>'+(e.x!==e.l?'<span class="grx">'+mark(snip(e.x,ts),ts)+'</span>':'')+'</a>').join('')+(hits.length>shown.length?'<div class="grn">ほかに '+(hits.length-shown.length)+' 件。語を追加すると絞れます</div>':(shown.length?'<div class="grn">'+hits.length+' 件</div>':''));
 box.hidden=false;}
function move(d){const as=[...box.querySelectorAll('.gr')];if(!as.length)return;sel=(sel+d+as.length)%as.length;as.forEach((a,k)=>a.classList.toggle('on',k===sel));as[sel].scrollIntoView({block:'nearest'});}
let t=0;inp.addEventListener('input',()=>{clearTimeout(t);t=setTimeout(run,120);});
inp.addEventListener('focus',()=>{load().catch(()=>{});if(inp.value.trim())run();});
inp.addEventListener('keydown',e=>{if(e.key==='ArrowDown'){e.preventDefault();move(1);}else if(e.key==='ArrowUp'){e.preventDefault();move(-1);}else if(e.key==='Enter'){const as=box.querySelectorAll('.gr');const a=as[sel<0?0:sel];if(a){e.preventDefault();location.href=a.href;}}else if(e.key==='Escape'){box.hidden=true;inp.blur();}});
document.addEventListener('click',e=>{if(!wrap.contains(e.target))box.hidden=true;});
document.addEventListener('keydown',e=>{if(e.key==='/'&&!/^(INPUT|TEXTAREA|SELECT)$/.test((document.activeElement||{}).tagName||'')){e.preventDefault();inp.focus();}});
})();