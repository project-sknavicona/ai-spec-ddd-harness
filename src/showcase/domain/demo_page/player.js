(function(){
  var $=function(x){return document.getElementById(x)},slides=[].slice.call(document.querySelectorAll('.slide')),voice=true,audio=$('au');
  var L=slides.map(function(s){return JSON.parse(s.dataset.lines||'[]')});
  var bar=document.getElementById('bar'),pos=document.getElementById('pos'),play=document.getElementById('play'),vbtn=document.getElementById('voice'),sbtn=document.getElementById('snd');
  // 効果音（Web Audio の短い音）。設計資料の図と同じ設定（sdh-snd）を覚えて共有する
  var SND=true,AC=null;try{SND=localStorage.getItem('sdh-snd')!=='0'}catch(e){}
  function tone(f,d,type,vol,dl){if(!SND)return;try{AC=AC||new(window.AudioContext||window.webkitAudioContext)();if(AC.state==='suspended')AC.resume();var t=AC.currentTime+(dl||0),o=AC.createOscillator(),g=AC.createGain();o.type=type||'sine';o.frequency.setValueAtTime(f,t);g.gain.setValueAtTime(0.0001,t);g.gain.exponentialRampToValueAtTime(vol||0.07,t+0.02);g.gain.exponentialRampToValueAtTime(0.0001,t+d);o.connect(g);g.connect(AC.destination);o.start(t);o.stop(t+d+0.05)}catch(e){}}
  var FX={tick:function(){tone(1046,0.07,'sine',0.04)},step:function(k){tone(392*Math.pow(2,(k%8)/5),0.22,'triangle',0.05)},start:function(){tone(523,0.18,'sine',0.06);tone(784,0.22,'sine',0.06,0.1)},end:function(){tone(659,0.3,'sine',0.07);tone(784,0.3,'sine',0.07,0.12);tone(1047,0.5,'sine',0.07,0.24)}};
  function syncSnd(){sbtn.setAttribute('aria-pressed',SND);sbtn.textContent=SND?'♪ 効果音：オン':'♪ 効果音：オフ'}
  sbtn.onclick=function(){SND=!SND;try{localStorage.setItem('sdh-snd',SND?'1':'0')}catch(e){}syncSnd();FX.tick()};syncSnd();
  // 要点や画面を押すと、そこを光らせる（クリックで確かめながら見られる）
  document.addEventListener('click',function(e){var li=e.target.closest&&e.target.closest('.slide.on .points li,.slide.on .win');if(!li)return;li.classList.remove('hit');void li.offsetWidth;li.classList.add('hit')});
  // ---- 再生 ----
  // i：スライド、j：セリフ。1 つのセリフは「話す（talk）→ 間（gap）」の順に進む。
  // mode：stop（止まっている）・play（続けて進む）・once（手で送ったので、そのセリフだけ話す）
  // 一時停止は、音声なら再生の位置を、待ち時間なら残りを覚えておき、そこから再開する。
  var GAP=350,TURN=900,i=0,j=0,mode='stop',phase='talk',timer=null,left=0,t0=0,cb=null,loaded=false;
  function line(){return L[i][j]||{t:'',a:'',ms:1200,x:0,f:''}}
  function wait(ms,f){clearTimeout(timer);cb=f;left=ms;t0=Date.now();timer=setTimeout(function(){timer=null;cb=null;f()},ms)}
  function halt(){if(timer){clearTimeout(timer);timer=null;left=Math.max(0,left-(Date.now()-t0))}audio.pause()}
  function setMode(m){mode=m;play.innerHTML=m==='stop'?'▶ 再生':'<i class="pz"></i> 一時停止'}
  // セリフの頭に置く（まだ話さない）
  function put(si,li){
    halt();cb=null;phase='talk';loaded=false;
    var ns=Math.max(0,Math.min(slides.length-1,si)),turn=ns!==i;i=ns;j=Math.max(0,Math.min(L[i].length-1,li));
    if(turn)FX.step(i);
    slides.forEach(function(s,k){s.classList.toggle('on',k===i);s.classList.toggle('off',k<i)});
    bar.style.width=(slides.length>1?i/(slides.length-1)*100:100)+'%';
    pos.textContent='スライド '+(i+1)+' / '+slides.length;
    var c=$('cap');c.textContent=line().t;c.classList.remove('in');void c.offsetWidth;c.classList.add('in');
    cues();point();
    $('sprev').disabled=i===0;$('prev').disabled=i===0&&j===0;$('snext').disabled=i===slides.length-1;$('next').disabled=i===slides.length-1&&j===L[i].length-1;
  }
  function cues(){var q=$('cues');q.textContent='';if(L[i].length<2)return;L[i].forEach(function(l,k){var b=document.createElement('button');b.type='button';b.className=k<j?'past':k===j?'now':'';b.title='セリフ '+(k+1)+'：'+l.t;b.setAttribute('aria-label',b.title);b.onclick=function(){jump(i,k)};q.appendChild(b)});var n=document.createElement('span');n.textContent='セリフ '+(j+1)+' / '+L[i].length;q.appendChild(n)}
  // 話す（続きがあれば続きから）
  function talk(){
    if(phase==='gap'){wait(left,after);return}
    if(cb&&!loaded){wait(left,cb);return}
    var l=line();
    if(!(voice&&l.a)){wait(l.ms,spoke);return}
    if(!loaded){audio.src=l.a;loaded=true}
    audio.onended=audio.onerror=function(){loaded=false;spoke()};
    var at=i+':'+j,p=audio.play();
    if(p&&p.catch)p.catch(function(e){if(at!==i+':'+j||mode==='stop'||(e&&e.name==='AbortError'))return;if(e&&e.name==='NotAllowedError'){setMode('stop');blocked(true);return}loaded=false;wait(line().ms,spoke)});
  }
  function spoke(){phase='gap';if(mode==='once'){phase='gap';left=0;setMode('stop');return}wait((j===L[i].length-1?TURN:GAP)+(line().x||0),after)}
  function after(){
    if(j<L[i].length-1){put(i,j+1);talk()}
    else if(i<slides.length-1){put(i+1,0);talk()}
    else{setMode('stop');phase='end';FX.end()}
  }
  function start(){blocked(false);if(phase==='end')put(0,0);setMode('play');talk()}
  function pause(){halt();setMode('stop')}
  // 手で送る：再生中ならそこから続け、止まっていれば、そのセリフだけ話す（次へは進まない）
  function jump(si,li){var m=mode;put(si,li);blocked(false);if(m!=='play'&&!voice){setMode('stop');return}setMode(m==='play'?'play':'once');talk()}
  function next(){if(j<L[i].length-1)jump(i,j+1);else if(i<slides.length-1)jump(i+1,0)}
  function prev(){if(j>0)jump(i,j-1);else if(i>0)jump(i-1,L[i-1].length-1)}
  function slide(d){var n=i+d;if(d<0&&j>0)n=i;if(n>=0&&n<slides.length)jump(n,0)}
  // ---- 今話している所を強調する ----
  function docOf(f){try{return f.contentDocument}catch(e){return null}}
  function point(){
    var s=slides[i],f=line().f,ks=f?f.split(/\s+/):[];
    s.querySelectorAll('.now').forEach(function(x){x.classList.remove('now')});
    s.querySelectorAll('.dim').forEach(function(x){x.classList.remove('dim')});
    s.querySelectorAll('.spot').forEach(function(x){x.remove()});
    var m=/^(s|li):(\d+)$/.exec(f);
    if(m){var box=s.querySelector(m[1]==='s'?'.summary':'.toc'),el=box&&box.children[+m[2]];if(el){box.classList.add('dim');el.classList.add('now')}return}
    var w=[].slice.call(s.querySelectorAll('.win')).pop();if(!w)return;
    if(w.classList.contains('term')){if(!ks.length)return;w.classList.add('dim');var ln=w.querySelectorAll('.ln'),first=null;ks.forEach(function(k){var r=k.split('-');for(var n=+r[0];n<=+(r[1]||r[0]);n++)if(ln[n-1]){ln[n-1].classList.add('now');first=first||ln[n-1]}});if(first)first.scrollIntoView({block:'nearest'});return}
    var fr=w.querySelector('iframe');
    if(fr){var d=docOf(fr);if(!d||!d.body)return;d.body.classList.toggle('sdh-dim',!!ks.length);d.querySelectorAll('.sdh-f,.sdh-p').forEach(function(x){x.classList.remove('sdh-f','sdh-p')});ks.forEach(function(k){d.querySelectorAll('[data-k="'+k+'"]').forEach(function(x,n){x.classList.add('sdh-f');for(var p=x.parentElement;p;p=p.parentElement)if(p.dataset&&p.dataset.k)p.classList.add('sdh-p');if(!n&&x.scrollIntoView)x.scrollIntoView({block:'nearest'})})});return}
    var im=w.querySelector('.shot img');
    if(!im||!im.naturalWidth)return;
    // 画面の写真は、強調する所があれば、そこを拡大して見せる（無ければ全体を見せる）
    var B=im.parentElement,bw=B.clientWidth,bh=B.clientHeight,k=Math.min(bw/im.naturalWidth,bh/im.naturalHeight),v=ks.length?ks[0].split(',').map(Number):null,z=1;
    if(v)z=Math.max(1,Math.min(2.2,.9*bw/(im.naturalWidth*k*v[2]/100),.86*bh/(im.naturalHeight*k*v[3]/100)));
    var W=im.naturalWidth*k*z,H=im.naturalHeight*k*z,at=function(all,box,mid){return all<=box?(box-all)/2:Math.min(0,Math.max(box-all,box/2-mid))};
    var X=at(W,bw,v?W*(v[0]+v[2]/2)/100:0),Y=at(H,bh,v?H*(v[1]+v[3]/2)/100:0);
    im.style.cssText='left:'+X+'px;top:'+Y+'px;width:'+W+'px;height:'+H+'px';
    if(v){var e=document.createElement('div');e.className='spot';e.style.cssText='left:'+(X+W*v[0]/100)+'px;top:'+(Y+H*v[1]/100)+'px;width:'+W*v[2]/100+'px;height:'+H*v[3]/100+'px';B.appendChild(e)}
  }
  // 図と端末の文字を、枠に収まるいちばん大きい大きさにする（はみ出さず、余りも少なくする）
  function fit(){
    document.querySelectorAll('.win iframe').forEach(function(f){var d=docOf(f);if(!d||!d.body||!f.clientHeight)return;var b=d.body,z=Math.max(.7,Math.min(1.7,f.clientWidth/600)); /* 幅の割に大きくしすぎると、図の文が細かく折れる */
      var over=function(){return b.getBoundingClientRect().height>f.clientHeight+1||d.documentElement.scrollWidth>f.clientWidth+1};
      for(b.style.zoom=z;z>.4&&over();){z-=.05;b.style.zoom=z}});
    document.querySelectorAll('.term pre').forEach(function(p){if(!p.clientHeight)return;var table=[].slice.call(p.querySelectorAll('.ln')).filter(function(l){return/\S {2,}\S/.test(l.textContent)});
      // 空白で桁をそろえた行（一覧表）は、途中で折れると読めないので、折れない大きさまで下げる
      var torn=function(){return table.some(function(l){return l.getClientRects().length>1||l.getBoundingClientRect().height>2.4*parseFloat(getComputedStyle(l).fontSize)})};
      for(var n=21;n>=10;n-=.5){p.style.fontSize=n+'px';if(p.scrollHeight<=p.clientHeight+1&&!torn())break}});
  }
  document.querySelectorAll('.win iframe').forEach(function(f){f.addEventListener('load',function(){fit();point()});var d=docOf(f);if(d)d.addEventListener('keydown',key)});
  document.querySelectorAll('.shot img').forEach(function(m){m.addEventListener('load',point)});
  window.addEventListener('resize',function(){fit();point()});
  if(document.fonts&&document.fonts.ready)document.fonts.ready.then(function(){fit();point()});
  // ブラウザーが音声の自動再生を止めたとき：止まった理由と、押すボタンを画面に出す（押せば、そこから続く）
  var note=null;
  function blocked(on){if(on&&!note){note=document.createElement('div');note.setAttribute('role','status');note.style.cssText='position:fixed;left:50%;top:14px;transform:translateX(-50%);max-width:92%;background:#fff3df;color:#5a3300;border:1px solid #e0b060;border-radius:8px;padding:10px 14px;font-size:15px;z-index:9;box-shadow:0 2px 8px rgba(0,0,0,.15)';note.textContent='ブラウザーが、音声の自動の再生を止めました。下の「▶ 再生」を押すと、始まります。';document.body.appendChild(note);play.style.outline='3px solid #e08a00'}else if(!on&&note){note.remove();note=null;play.style.outline=''}}
  $('prev').onclick=prev;$('next').onclick=next;$('sprev').onclick=function(){slide(-1)};$('snext').onclick=function(){slide(1)};
  play.onclick=function(){if(mode==='stop')start();else pause()};
  vbtn.onclick=function(){voice=!voice;vbtn.textContent=voice?'◉ 読み上げ：オン':'○ 読み上げ：オフ';var m=mode;if(m!=='stop'&&phase==='talk'){put(i,j);if(m==='play'){setMode(m);talk()}else setMode('stop')}};
  if(!L.some(function(x){return x.some(function(l){return l.a})})){vbtn.textContent='○ 音声なし（字幕だけ）';vbtn.disabled=true}
  function key(e){
    if(e.ctrlKey||e.metaKey||e.altKey||/^(INPUT|TEXTAREA|SELECT)$/.test((e.target||{}).tagName||''))return;
    var k=e.key,f=k==='ArrowRight'?(e.shiftKey?function(){slide(1)}:next):k==='ArrowLeft'?(e.shiftKey?function(){slide(-1)}:prev):k==='ArrowDown'||k==='PageDown'?function(){slide(1)}:k==='ArrowUp'||k==='PageUp'?function(){slide(-1)}:k===' '?play.onclick:null;
    if(f){e.preventDefault();f()}
  }
  document.addEventListener('keydown',key);
  // デモのページ（sdh explain）の中で開いているときは、章の「詳しく見る」で、ページの木の選択も移す
  document.addEventListener('click',function(e){var a=e.target.closest&&e.target.closest('.more a');if(!a||window.parent===window)return;e.preventDefault();try{window.parent.postMessage({sdhDemo:a.getAttribute('href')},'*')}catch(x){location.href=a.href}});
  // デモのページ（sdh explain）で紹介を押したとき：最初から再生する
  window.addEventListener('message',function(e){var d=e.data;if(d&&d.sdhPlay){put(0,0);window.focus();start()}});
  SND=false;put(0,0);fit();try{SND=localStorage.getItem('sdh-snd')!=='0'}catch(e){SND=true}
})();
