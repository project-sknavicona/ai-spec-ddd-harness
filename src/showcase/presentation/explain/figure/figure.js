
(function(){
if(window.__sdhFig)return;window.__sdhFig=1;
const RM=!!(window.matchMedia&&matchMedia('(prefers-reduced-motion: reduce)').matches);
const gb=(k,d)=>{try{const v=localStorage.getItem(k);return v===null?d:v==='1';}catch(e){return d;}};
const sb=(k,v)=>{try{localStorage.setItem(k,v?'1':'0');}catch(e){}};
let SND=gb('sdh-snd',true),SPK=gb('sdh-spk',false),AC=null,AU=null;
function tone(f,d,type,vol,dl){if(!SND)return;try{AC=AC||new(window.AudioContext||window.webkitAudioContext)();if(AC.state==='suspended')AC.resume();const t=AC.currentTime+(dl||0),o=AC.createOscillator(),g=AC.createGain();o.type=type||'sine';o.frequency.setValueAtTime(f,t);g.gain.setValueAtTime(0.0001,t);g.gain.exponentialRampToValueAtTime(vol||0.08,t+0.02);g.gain.exponentialRampToValueAtTime(0.0001,t+d);o.connect(g);g.connect(AC.destination);o.start(t);o.stop(t+d+0.05);}catch(e){}}
const S={tick:()=>tone(1046,0.07,'sine',0.04),layer:k=>tone(392*Math.pow(2,k/5),0.2,'triangle',0.07),hop:k=>tone(523*Math.pow(2,(k%12)/7),0.22,'sine',0.08),warn:()=>{tone(196,0.32,'triangle',0.1);tone(185,0.32,'triangle',0.07,0.06);},end:()=>{tone(659,0.3,'sine',0.07);tone(784,0.3,'sine',0.07,0.12);tone(1047,0.5,'sine',0.07,0.24);}};
// 読み上げは、sdh が VOICEVOX で作った音声（data-a）を鳴らす。作れなかったときは、その旨を図の上に出す
let GEN=0;
function hush(){GEN++;if(AU){try{AU.pause();}catch(e){}AU=null;}document.querySelectorAll('.say-on').forEach(e=>e.classList.remove('say-on'));}
// 枠の中の聞かせる文（data-a）を順に流し、流している行を強調する
async function speakIn(box){if(!SPK||!box)return;hush();const g=GEN;const els=[...box.querySelectorAll('[data-a]')];for(const e of els){if(g!==GEN)return;e.classList.add('say-on');await speak1(e.dataset.a,g);e.classList.remove('say-on');}}
function fail(){document.querySelectorAll('.icredit').forEach(c=>{c.hidden=false;c.classList.add('ifail');c.textContent='この資料には、図の読み上げの音声が入っていません。説明は、箱に触れると文字で読めます';});}
function speak(a){if(!SPK||!a)return Promise.resolve();hush();return speak1(a,GEN);}
function speak1(a,g){if(!SPK||!a||g!==GEN)return Promise.resolve();return new Promise(r=>{let done=false;const fin=()=>{if(!done){done=true;r();}};try{const au=new Audio(a);AU=au;au.onended=fin;au.onerror=()=>{fail();fin();};au.play().catch(()=>{fail();fin();});setTimeout(fin,60000);}catch(e){fin();}});}
const wait=ms=>new Promise(r=>setTimeout(r,ms));
const txt=el=>el?(el.innerText||el.textContent||'').replace(/\s+/g,' ').trim():'';
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
function ease(t){return t<.5?2*t*t:1-Math.pow(-2*t+2,2)/2;}
function anim(ms,fn){return new Promise(r=>{if(RM||ms<=0){fn(1);r();return;}const t0=performance.now();const st=now=>{const p=Math.min(1,(now-t0)/ms);fn(ease(p));if(p<1)requestAnimationFrame(st);else r();};requestAnimationFrame(st);});}
const NS='http://www.w3.org/2000/svg';
function mk(tag,a,parent){const e=document.createElementNS(NS,tag);for(const k in a)e.setAttribute(k,a[k]);if(parent)parent.appendChild(e);return e;}
function syncToggles(){document.querySelectorAll('.isnd').forEach(b=>b.setAttribute('aria-pressed',SND));document.querySelectorAll('.ispk').forEach(b=>b.setAttribute('aria-pressed',SPK));document.querySelectorAll('.icredit').forEach(c=>{c.hidden=!SPK;});}
document.addEventListener('click',e=>{
 const b=e.target.closest&&e.target.closest('.isnd,.ispk,[data-play-flow]');if(!b)return;
 if(b.classList.contains('isnd')){SND=!SND;sb('sdh-snd',SND);syncToggles();S.tick();}
 else if(b.classList.contains('ispk')){SPK=!SPK;sb('sdh-spk',SPK);syncToggles();if(!SPK)hush();S.tick();}
 else{const F=document.querySelector('.ifig[data-flow-layer]');if(F&&F._playFlow){e.preventDefault();F.scrollIntoView({behavior:RM?'auto':'smooth',block:'start'});F._playFlow(b.dataset.playFlow);}}
});
function init(F){
 const R=F.closest('.ilink')||F;
 const panel=F.querySelector('.ipanel');const hint=panel?panel.innerHTML:'';
 const tpl={};F.querySelectorAll('template[data-k]').forEach(t=>{tpl[t.dataset.k]=t.innerHTML;});
 const capEl=k=>F.querySelector('[data-cap="'+k+'"]');
 const keys=el=>(el.getAttribute('data-k')||'').split(' ').filter(Boolean);
 const items=[...R.querySelectorAll('[data-k]')].filter(e=>e.tagName!=='TEMPLATE'&&(e.closest('.ifig')===F||!e.closest('.ifig')));
 const btns=[...F.querySelectorAll('[data-go]')];const n=Math.max(0,btns.length-1); // 「すべて」（0）を除いた層の数
 let pin=null,busy=null;
 const show=html=>{if(!panel)return;panel.innerHTML=html;panel.classList.remove('pflash');void panel.offsetWidth;panel.classList.add('pflash');};
 function focusOn(el){const ks=keys(el),p=ks[0];F.classList.add('focus');R.classList.add('focus');items.forEach(e=>{const ek=keys(e);e.classList.toggle('on',ek.includes(p)||ks.includes(ek[0]));});if(tpl[p]!==undefined)show(tpl[p]);}
 function unfocus(){F.classList.remove('focus');R.classList.remove('focus');items.forEach(e=>e.classList.remove('on'));if(panel&&!pin&&!busy)panel.innerHTML=hint;}
 function setStep(k,quiet){
  F.querySelectorAll('[data-l]').forEach(e=>{const l=+e.getAttribute('data-l');const vis=k===0||(e.hasAttribute('data-only')?l===k:l<=k);e.classList.toggle('lhide',!vis);if(vis&&l===k&&!quiet&&!RM){e.classList.remove('lnew');void e.getBoundingClientRect();e.classList.add('lnew');}});
  btns.forEach(b=>b.setAttribute('aria-pressed',String(+b.dataset.go===k)));
  F.querySelectorAll('[data-cap]').forEach(c=>{c.hidden=+c.dataset.cap!==k;});
  if(!quiet)S.layer(k||n);
  if(F._onStep)F._onStep(k);
  pin=null;F.classList.remove('pinned');unfocus();}
 items.forEach(e=>{if(!e.hasAttribute('tabindex'))e.setAttribute('tabindex','0');
  if(e.tagName!=='A'&&!e.hasAttribute('role'))e.setAttribute('role','button');
  const on=()=>{if(!pin&&!busy)focusOn(e);};const off=()=>{if(!pin&&!busy)unfocus();};
  e.addEventListener('pointerenter',on);e.addEventListener('pointerleave',off);e.addEventListener('focus',on);e.addEventListener('blur',off);
  const act=ev=>{if(e.tagName==='A')return;ev.stopPropagation();if(busy)return;if(pin===e){pin=null;F.classList.remove('pinned');unfocus();S.tick();return;}pin=null;focusOn(e);pin=e;F.classList.add('pinned');(e.hasAttribute('data-warn')?S.warn:S.tick)();speakIn(panel);
   if(R!==F&&F.contains(e)){const row=R.querySelector('.ilink-t .on');if(row)row.scrollIntoView({block:'center',behavior:RM?'auto':'smooth'});}
   if(R!==F&&!F.contains(e)){F.scrollIntoView({block:'nearest'});}};
  e.addEventListener('click',act);e.addEventListener('keydown',ev=>{if(ev.key==='Enter'||ev.key===' '){ev.preventDefault();act(ev);}});});
 F.addEventListener('click',ev=>{if(pin&&!ev.target.closest('.ipanel,.ibar,[data-k]')){pin=null;F.classList.remove('pinned');unfocus();}});
 const tb=F.querySelector('.itour');let tour=null;
 function stopAll(){hush();if(tour){tour.stop=true;tour=null;}if(tb)tb.textContent='▶ 順に見せる';if(F._stopPlay)F._stopPlay();}
 btns.forEach(b=>b.addEventListener('click',()=>{stopAll();setStep(+b.dataset.go);speakIn(capEl(b.dataset.go));}));
 if(tb)tb.addEventListener('click',async()=>{if(tour){stopAll();return;}stopAll();const me=tour={stop:false};tb.textContent='■ 停止する';
  for(let k=1;k<=n;k++){if(me.stop)return;setStep(k);await Promise.all([speakIn(capEl(k)),wait(RM?900:3400)]);}
  if(!me.stop){setStep(0,true);S.end();tour=null;tb.textContent='▶ 順に見せる';}});
 const seqEls=[...F.querySelectorAll('[data-seq]')];
 if(seqEls.length){const m=Math.max(...seqEls.map(e=>+e.dataset.seq))+1;const r=F.querySelector('.iseq-r'),pb=F.querySelector('.iseq-p');let run=null;
  const at=i=>{F.classList.add('seqing');seqEls.forEach(e=>{const s=+e.dataset.seq;e.classList.toggle('done',s<=i);e.classList.toggle('cur',s===i);});if(r)r.value=i;const t=tpl['seq:'+i];if(t!==undefined)show(t);};
  const stopSeq=()=>{if(run){run.stop=true;run=null;}busy=null;if(pb)pb.textContent=pb.dataset.label;};
  if(r){r.max=m-1;r.addEventListener('input',()=>{stopSeq();at(+r.value);S.hop(+r.value);busy={};});}
  if(pb){pb.dataset.label=pb.textContent;pb.addEventListener('click',async()=>{if(run){stopSeq();return;}const me=run={stop:false};busy=me;pb.textContent='■ 停止する';
   for(let i=0;i<m;i++){if(me.stop)return;at(i);S.hop(i);await Promise.all([speakIn(panel),wait(RM?600:1600)]);}
   if(!me.stop){S.end();run=null;busy=null;pb.textContent='▶ もう一度';}});}
 }
 const fj=F.querySelector('script.iflows');if(fj){try{flows(F,JSON.parse(fj.textContent),{show,items,keys,panel,setBusy:b=>{busy=b;}});}catch(e){}}
 const sj=F.querySelector('script.istate');if(sj){try{states(F,JSON.parse(sj.textContent),{show,panel});}catch(e){}}
 syncToggles();
 // 初めは全部を見せる（1 つ目の層だけだと、図の大半が空いて見えるため）
 if(n)setStep(0,true);
 // 外から指す（#k=キー）：その要素が見える層へ切り替えて、説明を止めて出す
 F._pick=el=>{if(n){const b=F.querySelector('[data-go="0"]');if(b)b.click();}
  setTimeout(()=>{pin=null;focusOn(el);pin=el;F.classList.add('pinned');F.scrollIntoView({block:'start',behavior:RM?'auto':'smooth'});},RM?0:350);};
}
function flows(F,D,h){
 const svg=F.querySelector('.ishow svg');const sel=F.querySelector('.iflow-sel'),pb=F.querySelector('.iflow-p'),r=F.querySelector('.iflow-r');
 let tok=null,trail=null,run=null,cur=null;
 const fl=id=>D.flows.find(f=>f.id===id)||D.flows[0];
 const P=c=>D.pos[c]||[0,0];
 function ensure(){if(!tok){trail=mk('polyline',{class:'itrail',points:''},svg);tok=mk('circle',{class:'itok',r:11},svg);}}
 function clear(){if(tok){tok.remove();trail.remove();tok=trail=null;}F.querySelectorAll('.flowing').forEach(e=>e.classList.remove('flowing'));F.classList.remove('focus');h.items.forEach(e=>e.classList.remove('on'));}
 function mark(f,i){const s=f.steps[i];F.classList.add('focus');const ks=['ctx:'+s.c];if(i>0&&s.v)ks.push('rel:'+s.v);
  h.items.forEach(e=>{e.classList.toggle('on',ks.includes(h.keys(e)[0]));});
  F.querySelectorAll('.flowing').forEach(e=>e.classList.remove('flowing'));
  if(i>0&&s.v)h.items.forEach(e=>{if(h.keys(e)[0]==='rel:'+s.v&&e.tagName==='line')e.classList.add('flowing');});
  h.show('<div class="ist">'+esc(f.id)+'　手順 '+(i+1)+' / '+f.steps.length+'</div>'+s.h);if(r)r.value=i;}
 function place(f,i){ensure();const p=P(f.steps[i].c);tok.setAttribute('cx',p[0]);tok.setAttribute('cy',p[1]);trail.setAttribute('points',f.steps.slice(0,i+1).map(s=>P(s.c).join(',')).join(' '));mark(f,i);}
 async function hop(f,i){ensure();const a=P(f.steps[i-1].c),b=P(f.steps[i].c);const pts=f.steps.slice(0,i).map(s=>P(s.c).join(',')).join(' ');
  await anim(950,t=>{const x=a[0]+(b[0]-a[0])*t,y=a[1]+(b[1]-a[1])*t;tok.setAttribute('cx',x);tok.setAttribute('cy',y);trail.setAttribute('points',pts+' '+x+','+y);});place(f,i);}
 const stop=()=>{hush();if(run){run.stop=true;run=null;}h.setBusy(null);if(pb)pb.textContent='▶ 再生';};
 F._stopPlay=stop;
 async function play(id){stop();const f=fl(id);if(sel)sel.value=f.id;cur=f;const me=run={stop:false};h.setBusy(me);if(pb)pb.textContent='■ 停止する';if(r)r.max=f.steps.length-1;
  place(f,0);S.hop(0);await Promise.all([speakIn(h.panel),wait(RM?500:1300)]);
  for(let i=1;i<f.steps.length;i++){if(me.stop)return;await hop(f,i);if(me.stop)return;if(f.steps[i].w)S.warn();else S.hop(i);await Promise.all([speakIn(h.panel),wait(RM?500:1300)]);}
  if(!me.stop){S.end();h.show(h.panel.innerHTML+'<div class="iend">✓ '+esc(f.e)+'</div>');speak(f.end.a);run=null;h.setBusy({});if(pb)pb.textContent='▶ もう一度';}}
 if(pb)pb.addEventListener('click',()=>{if(run){stop();return;}play(sel?sel.value:D.flows[0].id);});
 if(sel)sel.addEventListener('change',()=>{stop();const f=fl(sel.value);cur=f;if(r){r.max=f.steps.length-1;}place(f,0);h.setBusy({});S.tick();});
 if(r)r.addEventListener('input',()=>{stop();const f=cur||fl(sel?sel.value:'');cur=f;r.max=f.steps.length-1;const i=Math.min(+r.value,f.steps.length-1);place(f,i);S.hop(i);h.setBusy({});});
 F._playFlow=id=>{const lay=F.dataset.flowLayer;const btn=F.querySelector('[data-go="'+lay+'"]');if(btn&&btn.getAttribute('aria-pressed')!=='true')btn.click();setTimeout(()=>play(id),RM?0:500);};
 F._onStep=k=>{if(k!==+F.dataset.flowLayer){stop();clear();}if(k===0||k===+F.dataset.flowLayer){const f=fl(sel?sel.value:'');cur=f;if(r)r.max=f.steps.length-1;}};
}
function states(F,D,h){
 const svg=F.querySelector('.ishow svg');let cur=D.start,tok=null;
 function place(){if(!tok)tok=mk('circle',{class:'itok',r:9},svg);const p=D.pos[cur];tok.setAttribute('cx',p[0]);tok.setAttribute('cy',p[1]);}
 function render(){const ops=D.moves.filter(m=>m[0]===cur);const term=D.term.includes(cur);
  let html='<div class="ist">今の状態</div><b class="ist-s">'+esc(cur)+'</b>';
  if(term)html+='<p>終端の状態です。ここから先へは移りません。</p>';
  html+=ops.length?'<p>この状態で実行できる操作です。押すと、マーカーが次の状態へ移ります。</p>':(term?'':'<p class="dim">この状態からできる操作はありません。</p>');
  html+='<div class="iops"></div>';h.show(html);const box=h.panel.querySelector('.iops');
  ops.forEach(m=>{const b=document.createElement('button');b.type='button';b.className='iop';b.textContent=m[2]+' → '+m[1];b.onclick=()=>go(m);box.appendChild(b);});
  const rb=document.createElement('button');rb.type='button';rb.className='iop ghost';rb.textContent='最初の状態へ戻す';rb.onclick=()=>{cur=D.start;place();S.tick();render();};box.appendChild(rb);
  F.querySelectorAll('[data-st]').forEach(e=>e.classList.toggle('on',e.dataset.st===cur));}
 async function go(m){const a=D.pos[m[0]],b=D.pos[m[1]];F.querySelectorAll('[data-mv]').forEach(e=>e.classList.toggle('flowing',e.dataset.mv===String(m[3])));
  await anim(750,t=>{const x=a[0]+(b[0]-a[0])*t,y=a[1]+(b[1]-a[1])*t-Math.sin(Math.PI*t)*36;tok.setAttribute('cx',x);tok.setAttribute('cy',y);});
  cur=m[1];place();if(D.term.includes(cur))S.end();else S.hop(D.states.indexOf(cur));render();speak(m[4]&&m[4].a);}
 place();render();
}
function count(){const els=[...document.querySelectorAll('[data-count]')];const ms=[...document.querySelectorAll('.meter.ianim')];
 const go=el=>{const to=+el.dataset.count;anim(1400,t=>{el.textContent=Math.round(to*t);});};
 if(!('IntersectionObserver' in window)){els.forEach(go);ms.forEach(m=>m.classList.add('seen'));return;}
 const io=new IntersectionObserver(es=>{es.forEach(en=>{if(!en.isIntersecting)return;io.unobserve(en.target);if(en.target.dataset.count!==undefined)go(en.target);else en.target.classList.add('seen');});},{threshold:.4});
 els.forEach(e=>io.observe(e));ms.forEach(e=>io.observe(e));}
// ツールチップ：ブラウザーの title は出るまでに間があり、文字の形もページと違うので、自前ですぐに出す
(function(){const tip=document.createElement('div');tip.className='tipbox';tip.setAttribute('role','tooltip');tip.hidden=true;document.body.appendChild(tip);
 document.querySelectorAll('[title]').forEach(e=>{if(e.closest('svg'))return;e.dataset.tip=e.getAttribute('title');e.removeAttribute('title');if(e.tagName==='DFN'&&!e.hasAttribute('tabindex'))e.setAttribute('tabindex','0');});
 let cur=null;
 const place=e=>{const r=e.getBoundingClientRect();tip.hidden=false;const w=tip.offsetWidth,h=tip.offsetHeight;let x=r.left+r.width/2-w/2;x=Math.max(8,Math.min(x,innerWidth-w-8));let y=r.bottom+6;if(y+h>innerHeight-8)y=r.top-h-6;tip.style.left=(x+scrollX)+'px';tip.style.top=(y+scrollY)+'px';};
 const show=e=>{cur=e;tip.textContent=e.dataset.tip;place(e);};const hide=()=>{cur=null;tip.hidden=true;};
 document.addEventListener('pointerover',ev=>{const e=ev.target.closest&&ev.target.closest('[data-tip]');if(e&&e!==cur)show(e);else if(!e&&cur)hide();});
 document.addEventListener('focusin',ev=>{const e=ev.target.closest&&ev.target.closest('[data-tip]');if(e)show(e);});
 document.addEventListener('focusout',hide);window.addEventListener('scroll',()=>{if(cur)place(cur);},{passive:true});
 document.addEventListener('keydown',ev=>{if(ev.key==='Escape')hide();});})();
document.querySelectorAll('.ifig').forEach(init);count();
(function(){const h=decodeURIComponent(location.hash||'');if(!h.startsWith('#k='))return;const key=h.slice(3);
 if(key.startsWith('flow:')){const F=document.querySelector('.ifig[data-flow-layer]');if(F&&F._playFlow)F._playFlow(key.slice(5));return;}
 for(const F of document.querySelectorAll('.ifig')){const el=[...F.querySelectorAll('[data-k]')].find(e=>e.tagName!=='TEMPLATE'&&(e.getAttribute('data-k')||'').split(' ')[0]===key);if(el&&F._pick){F._pick(el);return;}}})();
})();
